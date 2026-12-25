//! JSON-RPC 2.0 framing, the MCP methods and the state of the one project.

use crate::exec::{self, Policy, Session};
use crate::roots::Roots;
use crate::{prompts, resources, tools};
use argos_core::{Document, Project};
use serde_json::{Map, Value, json};

pub const NEWEST_PROTOCOL: &str = "2025-06-18";
pub const PROTOCOLS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
pub const INTERNAL_ERROR: i64 = -32603;
pub const RESOURCE_NOT_FOUND: i64 = -32002;

/// A protocol error: the request itself was wrong, not the work it asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
}

impl RpcError {
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        RpcError { code, message: message.into() }
    }
}

/// The headless server: one project, held in a `Document` that keeps no undo steps, so formula
/// columns and analysis links follow every change as they do in the app.
pub struct Server {
    doc: Document,
    session: Session,
    policy: Policy,
    protocol: String,
}

fn error_reply(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// One request or notification, checked for its envelope.
pub(crate) struct Request {
    /// `None` for a notification.
    pub id: Option<Value>,
    pub method: String,
    pub params: Value,
}

/// Checks the JSON-RPC envelope of `message`. `Err` holds the reply to send, or `None` when the message
/// gets no reply (a notification, or a reply from the client).
pub(crate) fn parse_message(message: Value) -> Result<Request, Option<Value>> {
    let Some(obj) = message.as_object() else {
        return Err(Some(error_reply(Value::Null, INVALID_REQUEST, "invalid request: not an object")));
    };
    let id = obj.get("id").cloned();
    if let Some(id) = &id
        && !(id.is_string() || id.is_number() || id.is_null())
    {
        return Err(Some(error_reply(
            Value::Null,
            INVALID_REQUEST,
            "invalid request: the id must be a string or number",
        )));
    }
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        if obj.contains_key("result") || obj.contains_key("error") {
            return Err(None);
        }
        // An object with no id is a notification: it gets no reply, valid or not.
        return Err(id.map(|id| error_reply(id, INVALID_REQUEST, "invalid request: no method")));
    };
    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        // A notification (no id) never gets a reply, valid or not.
        return Err(id.map(|id| error_reply(id, INVALID_REQUEST, "invalid request: jsonrpc must be \"2.0\"")));
    }
    let params = match obj.get("params") {
        None | Some(Value::Null) => Value::Object(Map::new()),
        Some(p) if p.is_object() || p.is_array() => p.clone(),
        Some(_) => {
            return Err(id.map(|id| error_reply(id, INVALID_PARAMS, "invalid params: must be an object")));
        }
    };
    Ok(Request { id, method: method.to_string(), params })
}

/// The reply to request `id` for `result`.
pub(crate) fn reply_value(id: Value, result: Result<Value, RpcError>) -> Value {
    match result {
        Ok(v) => json!({"jsonrpc": "2.0", "id": id, "result": v}),
        Err(e) => error_reply(id, e.code, &e.message),
    }
}

/// The result of `prompts/get`.
pub(crate) fn prompts_get(params: &Value) -> Result<Value, RpcError> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::new(INVALID_PARAMS, "invalid params: missing the prompt \"name\""))?;
    let args = match params.get("arguments") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(a)) => a.clone(),
        Some(_) => return Err(RpcError::new(INVALID_PARAMS, "invalid params: \"arguments\" must be an object")),
    };
    prompts::get(name, &args).map_err(|e| RpcError::new(INVALID_PARAMS, format!("invalid params: {e}")))
}

/// The protocol version to speak for an `initialize` request.
pub(crate) fn negotiate(params: &Value) -> Result<String, RpcError> {
    let asked = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::new(INVALID_PARAMS, "invalid params: missing \"protocolVersion\""))?;
    Ok(if PROTOCOLS.contains(&asked) { asked.to_string() } else { NEWEST_PROTOCOL.to_string() })
}

/// The result of `initialize`.
pub(crate) fn initialize_result(protocol: &str, instructions: String) -> Value {
    json!({
        "protocolVersion": protocol,
        "capabilities": {
            "tools": {"listChanged": false},
            "resources": {"subscribe": false, "listChanged": false},
            "prompts": {"listChanged": false}
        },
        "serverInfo": {"name": "argos-mcp", "version": env!("CARGO_PKG_VERSION")},
        "instructions": instructions
    })
}

impl Server {
    pub fn new(roots: Roots) -> Server {
        let mut doc = Document::new(Project::made_now());
        doc.set_limit(0);
        Server {
            doc,
            session: Session::default(),
            policy: Policy::headless(roots),
            protocol: NEWEST_PROTOCOL.to_string(),
        }
    }

    /// The project the server holds.
    pub fn project(&self) -> &argos_core::Project {
        self.doc.project()
    }

    /// Handles one line of input and returns the line to send back, if any.
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let reply = match serde_json::from_str::<Value>(line) {
            Err(e) => Some(error_reply(Value::Null, PARSE_ERROR, &format!("parse error: {e}"))),
            Ok(Value::Array(items)) => {
                if items.is_empty() {
                    Some(error_reply(Value::Null, INVALID_REQUEST, "invalid request: an empty batch"))
                } else {
                    let replies: Vec<Value> = items.into_iter().filter_map(|m| self.handle_message(m)).collect();
                    if replies.is_empty() { None } else { Some(Value::Array(replies)) }
                }
            }
            Ok(message) => self.handle_message(message),
        };
        reply.map(|v| v.to_string())
    }

    /// Handles one JSON-RPC message. Notifications and replies from the client get no answer.
    pub fn handle_message(&mut self, message: Value) -> Option<Value> {
        let request = match parse_message(message) {
            Ok(r) => r,
            Err(reply) => return reply,
        };
        let result = self.dispatch(&request.method, &request.params);
        let id = request.id?;
        Some(reply_value(id, result))
    }

    fn dispatch(&mut self, method: &str, params: &Value) -> Result<Value, RpcError> {
        match method {
            "initialize" => self.initialize(params),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tools::list()})),
            "tools/call" => self.call_tool(params),
            "resources/list" => Ok(json!({"resources": resources::list(self.doc.project())})),
            "resources/templates/list" => Ok(json!({"resourceTemplates": resources::templates()})),
            "resources/read" => {
                let uri = params
                    .get("uri")
                    .and_then(Value::as_str)
                    .ok_or_else(|| RpcError::new(INVALID_PARAMS, "invalid params: missing \"uri\""))?;
                match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    resources::read(self.doc.project(), uri)
                })) {
                    Ok(r) => r,
                    Err(_) => Err(RpcError::new(INTERNAL_ERROR, "internal error while reading the resource")),
                }
            }
            "prompts/list" => Ok(prompts::list()),
            "prompts/get" => prompts_get(params),
            m if m.starts_with("notifications/") => Ok(json!({})),
            m => Err(RpcError::new(METHOD_NOT_FOUND, format!("method not found: {m}"))),
        }
    }

    fn initialize(&mut self, params: &Value) -> Result<Value, RpcError> {
        self.protocol = negotiate(params)?;
        Ok(initialize_result(&self.protocol, self.instructions()))
    }

    fn instructions(&self) -> String {
        let roots = if self.policy.roots.is_empty() {
            "No folder is allowed (the server was started without --root), so tools that read or write files refuse."
                .to_string()
        } else {
            let list: Vec<String> =
                self.policy.roots.dirs().iter().map(|d| crate::roots::plain(d.clone()).display().to_string()).collect();
            format!(
                "Files can be read and written only under: {}. Relative paths start at the first folder.",
                list.join(", ")
            )
        };
        format!(
            "Argos holds one project per server. Workbooks, sheets, columns and graphs are named by their names \
             (Book1, Sheet1, B, Graph1), never by numbers; rows count from 1. Start with import_files or \
             open_project, look with list_contents and read_columns, then plot, analyze, fit, export_graph \
             and save_project. {roots}"
        )
    }

    fn call_tool(&mut self, params: &Value) -> Result<Value, RpcError> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| RpcError::new(INVALID_PARAMS, "invalid params: missing the tool \"name\""))?;
        let args = match params.get("arguments") {
            None | Some(Value::Null) => Value::Object(Map::new()),
            Some(a) if a.is_object() => a.clone(),
            Some(_) => return Err(RpcError::new(INVALID_PARAMS, "invalid params: \"arguments\" must be an object")),
        };
        if !tools::exists(name) {
            return Err(RpcError::new(INVALID_PARAMS, format!("unknown tool: {name}")));
        }
        let structured = self.protocol == NEWEST_PROTOCOL;
        // The executor catches a panic of the tool itself; this guards the rest of the call.
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            exec::run_on_document(&mut self.doc, &mut self.session, &self.policy, name, &args)
        }));
        Ok(match done {
            Ok(Ok(out)) => out.into_result(structured),
            Ok(Err(e)) => e.into_result(structured),
            Err(_) => json!({
                "content": [{"type": "text", "text": "internal error: the tool failed unexpectedly; the project may be unchanged"}],
                "isError": true
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Server {
        Server::new(Roots::default())
    }

    fn reply(s: &mut Server, line: &str) -> Value {
        serde_json::from_str(&s.handle_line(line).expect("a reply")).unwrap()
    }

    fn code(v: &Value) -> i64 {
        v["error"]["code"].as_i64().unwrap_or_else(|| panic!("no error in {v}"))
    }

    #[test]
    fn malformed_json_is_a_parse_error() {
        let mut s = server();
        for bad in ["{", "not json", "{\"jsonrpc\":\"2.0\",", "[1,"] {
            let r = reply(&mut s, bad);
            assert_eq!(code(&r), PARSE_ERROR, "{bad}");
            assert_eq!(r["id"], Value::Null);
        }
    }

    #[test]
    fn unknown_methods_are_not_found() {
        let mut s = server();
        let r = reply(&mut s, r#"{"jsonrpc":"2.0","id":7,"method":"no/such"}"#);
        assert_eq!(code(&r), METHOD_NOT_FOUND);
        assert_eq!(r["id"], 7);
    }

    #[test]
    fn bad_params_are_invalid_params() {
        let mut s = server();
        let cases = [
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{}}"#,
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"no_such_tool"}}"#,
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"new_project","arguments":[1]}}"#,
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":"x"}"#,
            r#"{"jsonrpc":"2.0","id":1,"method":"resources/read","params":{}}"#,
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        ];
        for c in cases {
            assert_eq!(code(&reply(&mut s, c)), INVALID_PARAMS, "{c}");
        }
    }

    #[test]
    fn invalid_requests_are_refused() {
        let mut s = server();
        assert_eq!(code(&reply(&mut s, "42")), INVALID_REQUEST);
        assert_eq!(code(&reply(&mut s, "[]")), INVALID_REQUEST);
        assert_eq!(code(&reply(&mut s, r#"{"jsonrpc":"2.0","id":1}"#)), INVALID_REQUEST);
        assert_eq!(code(&reply(&mut s, r#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#)), INVALID_REQUEST);
        assert_eq!(code(&reply(&mut s, r#"{"jsonrpc":"2.0","id":[1],"method":"ping"}"#)), INVALID_REQUEST);
    }

    #[test]
    fn notifications_get_no_reply() {
        let mut s = server();
        assert!(s.handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
        assert!(s.handle_line(r#"{"jsonrpc":"2.0","method":"notifications/anything"}"#).is_none());
        // Even a request-shaped call without an id is a notification.
        assert!(s.handle_line(r#"{"jsonrpc":"2.0","method":"ping"}"#).is_none());
        assert!(s.handle_line(r#"{"jsonrpc":"2.0","method":"no/such"}"#).is_none());
        // A notification with a bad envelope gets no reply either.
        assert!(s.handle_line(r#"{"jsonrpc":"1.0","method":"ping"}"#).is_none());
        assert!(s.handle_line(r#"{"method":"notifications/initialized"}"#).is_none());
        assert!(s.handle_line(r#"{"jsonrpc":2,"method":"ping","params":"x"}"#).is_none());
        assert!(s.handle_line(r#"{"jsonrpc":"2.0","method":5}"#).is_none());
        assert!(s.handle_line(r#"{"jsonrpc":"2.0","params":{}}"#).is_none());
        assert!(s.handle_line("{}").is_none());
        // A reply from the client is not answered.
        assert!(s.handle_line(r#"{"jsonrpc":"2.0","id":3,"result":{}}"#).is_none());
    }

    #[test]
    fn ping_and_batches() {
        let mut s = server();
        let r = reply(&mut s, r#"{"jsonrpc":"2.0","id":"a","method":"ping"}"#);
        assert_eq!(r["result"], json!({}));
        assert_eq!(r["id"], "a");
        let r = reply(
            &mut s,
            r#"[{"jsonrpc":"2.0","id":1,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/initialized"},{"jsonrpc":"2.0","id":2,"method":"x"}]"#,
        );
        let list = r.as_array().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0]["id"], 1);
        assert_eq!(code(&list[1]), METHOD_NOT_FOUND);
        assert!(s.handle_line(r#"[{"jsonrpc":"2.0","method":"notifications/initialized"}]"#).is_none());
    }

    #[test]
    fn initialize_negotiates_the_version() {
        let mut s = server();
        let init = |v: &str| {
            format!(r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"{v}"}}}}"#)
        };
        for v in PROTOCOLS {
            assert_eq!(reply(&mut s, &init(v))["result"]["protocolVersion"], v);
        }
        let r = reply(&mut s, &init("1999-01-01"));
        assert_eq!(r["result"]["protocolVersion"], NEWEST_PROTOCOL);
        assert_eq!(r["result"]["serverInfo"]["name"], "argos-mcp");
        assert_eq!(r["result"]["capabilities"]["tools"]["listChanged"], false);
        assert!(r["result"]["instructions"].as_str().unwrap().contains("--root"));
    }

    #[test]
    fn tools_list_has_every_tool_with_a_schema() {
        let mut s = server();
        let r = reply(&mut s, r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
        let tools = r["result"]["tools"].as_array().unwrap();
        assert!(tools.len() >= 16);
        for t in tools {
            assert!(t["name"].is_string() && t["description"].is_string(), "{t}");
            assert_eq!(t["inputSchema"]["type"], "object", "{t}");
            assert!(t["annotations"]["readOnlyHint"].is_boolean(), "{t}");
        }
    }

    #[test]
    fn prompts_are_listed_and_fetched() {
        let mut s = server();
        let init = reply(
            &mut s,
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
        );
        assert_eq!(init["result"]["capabilities"]["prompts"]["listChanged"], false);
        let l = reply(&mut s, r#"{"jsonrpc":"2.0","id":2,"method":"prompts/list"}"#);
        assert_eq!(l["result"]["prompts"].as_array().unwrap().len(), 3);
        let g = reply(
            &mut s,
            r#"{"jsonrpc":"2.0","id":3,"method":"prompts/get","params":{"name":"fit_curve","arguments":{"column":"B","model":"Gauss"}}}"#,
        );
        let text = g["result"]["messages"][0]["content"]["text"].as_str().unwrap();
        assert!(text.contains("Gauss") && text.contains("fit"), "{g}");
        for bad in [
            r#"{"jsonrpc":"2.0","id":4,"method":"prompts/get","params":{"name":"nope"}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"prompts/get","params":{"name":"fit_curve","arguments":{"column":"B"}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"prompts/get","params":{}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"prompts/get","params":{"name":"fit_curve","arguments":[1]}}"#,
        ] {
            assert_eq!(code(&reply(&mut s, bad)), INVALID_PARAMS, "{bad}");
        }
    }

    #[test]
    fn a_failing_tool_is_a_tool_error_not_a_protocol_error() {
        let mut s = server();
        let r = reply(
            &mut s,
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"set_column_values","arguments":{"column":"B"}}}"#,
        );
        assert!(r.get("error").is_none(), "{r}");
        assert_eq!(r["result"]["isError"], true);
        assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("missing field \"formula\""), "{r}");
    }

    #[test]
    fn file_tools_refuse_without_a_root() {
        let mut s = server();
        let r = reply(
            &mut s,
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"open_project","arguments":{"path":"a.opj"}}}"#,
        );
        assert_eq!(r["result"]["isError"], true);
        assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("--root"));
    }
}
