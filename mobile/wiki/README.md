# The wiki

One Markdown file for each page, `menu.txt` for the order, `pictures/` for the pictures, and a small program in `build/` that makes a static site of them.

    cd wiki/build && cargo run --release -- OUT      # OUT: a folder, written anew
    cargo test                                       # the checks. PYTHON=... one with fonttools and brotli, to look into the fonts for private traces

The site has only relative links, so it works at any address and from a folder. It loads nothing from other servers. The program needs the engine's source beside the app (`../work/orca` in the working folders, `..` in the public repository).

## Writing

- A page begins with `title`, `about` (50 to 165 letters, for search engines) and, when the title is long, `short` for the menu.
- `##` and `###` make the headings. `## A heading {#name}` gives it an anchor of its own. Links go to `page.md#name`.
- **Bold is only for words of the program**, exactly as they stand on the screen. A test looks for each of them in the source. A lead-in that ends with a colon is written in *italics*.
- `[Layer height](settings.md#layer_height)` leads to the entry of that setting, on whatever page it is.
- A picture stands by itself: `![what it shows](pictures/name.webp "caption")`.
- `> [!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` begin a box.
- `{{name}}` on a line of its own is a list made from the program's own data (`build/src/expand.rs`).

## The settings

The pages "All settings" are made from `web/pagekit/tests/data/engine.json.gz`: the engine's answers to `config.schema`, stored by `web/test/data.mjs`. Do that again when settings change, then build the wiki. The file says which version its page had; the program stops when that is not the one in `VERSION`. `--other-settings` builds all the same, for work in between.

The list of shortcuts is `data/shortcuts.json`, taken from the running core with `data/take.steps`.

## Links from the program

The address is `APP_WIKI` in `core/src/AppName.h`, and nowhere else. `wiki_page("calibration-tests#temperature")` in C++ (`core/src/Wiki.hpp`) and in the web page (`web/pagekit/src/wiki.rs`), `app.wikiPage("...")` in Kotlin. `settings#KEY` is the entry of a setting: `settings.html` leads on to the page it is on. The test `every_link_of_the_program_is_answered` reads all these calls in the source and fails when a page or place is not there.

## Pictures

Taken with `linux/try-desk.sh` from the real program, scheme Graphite, cut to what is meant. When `NAME-whole.webp` lies beside `NAME.webp`, a press on the picture opens the whole one.
