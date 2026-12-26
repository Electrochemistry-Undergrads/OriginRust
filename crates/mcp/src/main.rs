//! `argos-mcp`: the MCP server alone, without the desktop app.

fn main() -> std::process::ExitCode {
    argos_mcp::stdio::run(std::env::args().skip(1))
}
