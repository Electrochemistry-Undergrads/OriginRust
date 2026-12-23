# T747: A legend title apart from the entries

**Status:** done 2026-12-22, **not measured**. A legend title is stored apart from the legend text. An automatic
legend with a title stays automatic, and Update Legend and Reconstruct Legend keep the title. It is added with Add
Legend Title..., and edited or removed in the legend editor and in Plot Details > Legend.
**Size:** S. **Source:** greyed inventory package B3 (Graph > Legend, and the right-click menu of a legend); follows
[T751](T751-legend-title.md), which built the entry with the title as the first line of the text.
**Spec:** `docs/spec/graphing.md` ("Legend title").

## Origin facts

- [The forum answer of Origin's staff](https://my.originlab.com/forum/topic.asp?TOPIC_ID=47919): a title is a fixed text in
  the first line of the legend.
- [Release notes of Origin 2024](https://www.originlab.com/ReleaseNotes/index.aspx?v=2024), corrected faults of graphs: text before
  the legend entries is kept when the legend is reconstructed or updated. The same forum topic says so. An
  earlier version of this brief gave the help page "Graph legends" as the source; a search did not find such a sentence
  there. All of this was read as search extracts on 2026-12-22; the pages could not be opened from here.
- The user guide still says that Reconstruct overwrites all customizations and Update keeps them.
- Not known: the text and the look of a new title in the newer versions.

## Built

- `Legend::title` (`crates/core/src/graph.rs`), with `shown_title`, `set_title`, `titled` and the reading of the
  short-lived `title_row` in `crates/core/src/legend_title.rs`. That flag was in no release.
- Drawing in `draw_legend` (`crates/plot/src/layout.rs`): the rows of the title above all columns.
- A Title box in the legend editor and in Plot Details > Legend. The editor's format buttons work on the box
  with the caret.
- `.opj`: the title is the first line of the text, also above automatic entries.
- From the "Left" list of T751: Plot Details shows the entries of stacked columns and bars in the drawn order, and
  Reconstruct, Update and Edit Legend Text of the Graph menu work on the legend that lists the active layer's
  plots.

## Left

- Nothing is measured against an Origin version that has the entry.
- A legend read from an `.opj` file without its companion has its title as the first line of the text, as an entry. Add Legend Title makes it
  a title. Reconstruct Legend before that removes the line, as Origin before 2024 does.
- Graph > Legend > Legend Properties... still opens the active layer's own legend settings.
- An open legend editor writes its own title on OK, also when the title was changed elsewhere in the meantime. Its
  text and font always worked this way.
- A Copy Format > All kept by a build of 2026-12-22 (`title_row`) pastes its title as an entry.
- The "Left" list of T751 holds the rest.

## Don't

Don't put the title into `Legend::text`: the automatic text would stop following the plots.
