use super::*;

#[test]
fn paragraphs_emphasis_and_code_come_back_as_markdown() {
    let md = to_markdown("<p>One <strong>two</strong> <em>three</em> <code>a`b</code></p><p>Four</p>");
    assert_eq!(md, "One **two** *three* ``a`b``\n\nFour");
}

#[test]
fn emphasis_around_code_comes_back_as_markdown_that_reads_so() {
    let md = to_markdown("<p><strong><code>bullpen</code></strong>: and <em><code>a</code> b</em></p>");
    assert_eq!(md, "**`bullpen`**: and *`a` b*");
}

#[test]
fn a_fence_keeps_its_text_as_it_is() {
    let md = to_markdown("<pre><code>let a = &lt;b&gt; * 2;\n```</code></pre>");
    assert_eq!(md, "````\nlet a = <b> * 2;\n```\n````");
}

#[test]
fn lists_nest_and_keep_their_start() {
    let md = to_markdown("<ol start=\"3\"><li>a</li><li><p>b</p><ul><li>c</li></ul></li></ol>");
    assert_eq!(md, "3. a\n4. b\n\n   - c");
}

#[test]
fn a_table_is_a_pipe_table() {
    let md = to_markdown(
        "<table><thead><tr><th>A</th><th>B</th></tr></thead><tbody><tr><td>1</td><td>x|y</td></tr></tbody></table>",
    );
    assert_eq!(md, "| A | B |\n| --- | --- |\n| 1 | x\\|y |");
}

#[test]
fn links_keep_their_address() {
    let md = to_markdown(
        "<p><a href=\"https://example.test/a?b=1&amp;c=2\" rel=\"noopener noreferrer\" target=\"_blank\">see</a></p>",
    );
    assert_eq!(md, "[see](<https://example.test/a?b=1&c=2>)");
}

#[test]
fn text_that_looks_like_markup_stays_text() {
    let md = to_markdown("<p>2. not a list, *not em*, &lt;b&gt; # x</p>");
    assert_eq!(md, "2\\. not a list, \\*not em\\*, \\<b\\> \\# x");
}

#[test]
fn a_tight_list_item_without_a_paragraph_is_inline() {
    let md = to_markdown("<ul><li>one <strong>b</strong></li><li>two</li></ul>");
    assert_eq!(md, "- one **b**\n- two");
}
