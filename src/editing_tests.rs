use std::path::PathBuf;

use karet_core::LineCol;
use karet_treesitter::languages;

use super::*;

#[test]
fn test_cursor_move_with_extend_creates_selection() {
    let mut buffer = TextBuffer::from_text("line 1\nline 2");
    let mut state = EditorState::new();

    let changed = handle_action(
        Action::MoveRight { extend: true },
        &mut buffer,
        &mut state,
        &OutputDestination::Stdout,
        &mut None,
        &mut Vec::new(),
    )
    .unwrap();

    assert!(!changed);
    assert_eq!(state.cursor(), LineCol::new(0, 1));
    let sel = state.selection_range().unwrap();
    assert_eq!(sel.start, LineCol::new(0, 0));
    assert_eq!(sel.end, LineCol::new(0, 1));
}

#[test]
fn test_cursor_move_without_extend_clears_selection() {
    let mut buffer = TextBuffer::from_text("line 1\nline 2");
    let mut state = EditorState::new();

    let changed = handle_action(
        Action::MoveRight { extend: false },
        &mut buffer,
        &mut state,
        &OutputDestination::Stdout,
        &mut None,
        &mut Vec::new(),
    )
    .unwrap();

    assert!(!changed);
    assert_eq!(state.cursor(), LineCol::new(0, 1));
    let sel = state.selection_range();
    assert!(sel.is_none() || sel.unwrap().start == sel.unwrap().end);
}

#[test]
fn test_indent_and_dedent() {
    let mut buffer = TextBuffer::from_text("hello\nworld");
    let mut state = EditorState::new();
    let dest = OutputDestination::Stdout;

    handle_action(
        Action::Indent,
        &mut buffer,
        &mut state,
        &dest,
        &mut None,
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(buffer.text(), "    hello\nworld");

    handle_action(
        Action::Dedent,
        &mut buffer,
        &mut state,
        &dest,
        &mut None,
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(buffer.text(), "hello\nworld");
}

#[test]
fn test_toggle_comment() {
    let mut buffer = TextBuffer::from_text("fn main() {\n    let x = 1;\n}\n");
    let mut state = EditorState::new();
    let dest = OutputDestination::File(PathBuf::from("test.rs"));
    let mut syntax = Some(SyntaxState::new(languages::RUST.unwrap(), &buffer.text()));

    handle_action(
        Action::ToggleComment,
        &mut buffer,
        &mut state,
        &dest,
        &mut syntax,
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(buffer.text(), "// fn main() {\n    let x = 1;\n}\n");

    handle_action(
        Action::ToggleComment,
        &mut buffer,
        &mut state,
        &dest,
        &mut syntax,
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(buffer.text(), "fn main() {\n    let x = 1;\n}\n");
}

#[test]
fn test_multi_language_comment_toggling() {
    let mut py_buffer = TextBuffer::from_text("def hello(): pass");
    let mut py_state = EditorState::new();
    let py_dest = OutputDestination::File(PathBuf::from("test.py"));
    let mut py_syntax = Some(SyntaxState::new(
        languages::PYTHON.unwrap(),
        &py_buffer.text(),
    ));

    handle_action(
        Action::ToggleComment,
        &mut py_buffer,
        &mut py_state,
        &py_dest,
        &mut py_syntax,
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(py_buffer.text(), "# def hello(): pass");

    handle_action(
        Action::ToggleComment,
        &mut py_buffer,
        &mut py_state,
        &py_dest,
        &mut py_syntax,
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(py_buffer.text(), "def hello(): pass");

    let mut html_buffer = TextBuffer::from_text("<div>hello</div>");
    let mut html_state = EditorState::new();
    let html_dest = OutputDestination::File(PathBuf::from("index.html"));
    let mut html_syntax = Some(SyntaxState::new(
        languages::HTML.unwrap(),
        &html_buffer.text(),
    ));

    handle_action(
        Action::ToggleComment,
        &mut html_buffer,
        &mut html_state,
        &html_dest,
        &mut html_syntax,
        &mut Vec::new(),
    )
    .unwrap();
    assert_eq!(html_buffer.text(), "<!-- <div>hello</div> -->");
}

#[test]
fn test_closing_bracket_auto_dedent() {
    let text = "fn test() {\n        \n";
    let mut buffer = TextBuffer::from_text(text);
    let mut state = EditorState::new();
    state.set_caret(&buffer, LineCol::new(1, 8));
    let dest = OutputDestination::File(PathBuf::from("test.rs"));
    let mut syntax = Some(SyntaxState::new(languages::RUST.unwrap(), text));
    let mut closers = Vec::new();

    handle_action(
        Action::InsertChar('}'),
        &mut buffer,
        &mut state,
        &dest,
        &mut syntax,
        &mut closers,
    )
    .unwrap();

    assert_eq!(buffer.text(), "fn test() {\n}\n");
    assert_eq!(state.cursor(), LineCol::new(1, 1));
}

#[test]
fn test_closing_bracket_dedent_without_preexisting_pair() {
    let text = "impl Foo {\n    bar()\n        ";
    let mut buffer = TextBuffer::from_text(text);
    let mut state = EditorState::new();
    state.set_caret(&buffer, LineCol::new(2, 8));
    let dest = OutputDestination::File(PathBuf::from("test.rs"));
    let mut syntax = Some(SyntaxState::new(languages::RUST.unwrap(), text));
    let mut closers = Vec::new();

    handle_action(
        Action::InsertChar('}'),
        &mut buffer,
        &mut state,
        &dest,
        &mut syntax,
        &mut closers,
    )
    .unwrap();

    assert_eq!(buffer.text(), "impl Foo {\n    bar()\n}");
    assert_eq!(state.cursor(), LineCol::new(2, 1));
}

fn run_actions(
    actions: &[Action],
    dest: &OutputDestination,
    syntax: &mut Option<SyntaxState>,
) -> (TextBuffer, EditorState, Vec<LineCol>) {
    let mut buffer = TextBuffer::from_text("");
    let mut state = EditorState::new();
    let mut closers = Vec::new();
    for &action in actions {
        handle_action(action, &mut buffer, &mut state, dest, syntax, &mut closers).unwrap();
    }
    (buffer, state, closers)
}

#[test]
fn test_autopair_insert_and_step_over() {
    let dest = OutputDestination::File(PathBuf::from("test.rs"));
    let mut syntax = Some(SyntaxState::new(languages::RUST.unwrap(), ""));

    let (buffer, state, closers) = run_actions(&[Action::InsertChar('{')], &dest, &mut syntax);
    assert_eq!(buffer.text(), "{}");
    assert_eq!(state.cursor(), LineCol::new(0, 1));
    assert_eq!(closers, vec![LineCol::new(0, 1)]);

    let (buffer, state, closers) = run_actions(
        &[Action::InsertChar('{'), Action::InsertChar('}')],
        &dest,
        &mut syntax,
    );
    assert_eq!(buffer.text(), "{}");
    assert_eq!(state.cursor(), LineCol::new(0, 2));
    assert_eq!(closers, []);
}

#[test]
fn test_autopair_empty_backspace() {
    let dest = OutputDestination::File(PathBuf::from("test.rs"));
    let mut syntax = Some(SyntaxState::new(languages::RUST.unwrap(), ""));
    let (buffer, state, _) = run_actions(
        &[Action::InsertChar('{'), Action::DeleteBackward],
        &dest,
        &mut syntax,
    );
    assert_eq!(buffer.text(), "");
    assert_eq!(state.cursor(), LineCol::new(0, 0));
}

#[test]
fn test_autopair_newline_bracket_expansion() {
    let dest = OutputDestination::File(PathBuf::from("test.rs"));
    let mut syntax = Some(SyntaxState::new(languages::RUST.unwrap(), ""));
    let (buffer, state, _) = run_actions(
        &[Action::InsertChar('{'), Action::InsertNewline],
        &dest,
        &mut syntax,
    );
    assert_eq!(buffer.text(), "{\n    \n}");
    assert_eq!(state.cursor(), LineCol::new(1, 4));
}

#[test]
fn test_autopair_step_over_after_typing_inside() {
    let mut syntax = None;
    let (buffer, state, closers) = run_actions(
        &[
            Action::InsertChar('['),
            Action::InsertChar('0'),
            Action::InsertChar(']'),
        ],
        &OutputDestination::Stdout,
        &mut syntax,
    );
    assert_eq!(buffer.text(), "[0]");
    assert_eq!(state.cursor(), LineCol::new(0, 3));
    assert_eq!(closers, []);
}

#[test]
fn test_autopair_step_over_after_backspace_inside() {
    let mut syntax = None;
    let (buffer, state, closers) = run_actions(
        &[
            Action::InsertChar('['),
            Action::InsertChar('a'),
            Action::DeleteBackward,
            Action::InsertChar(']'),
        ],
        &OutputDestination::Stdout,
        &mut syntax,
    );
    assert_eq!(buffer.text(), "[]");
    assert_eq!(state.cursor(), LineCol::new(0, 2));
    assert_eq!(closers, []);
}

#[test]
fn test_autopair_step_over_arithmetic_expression_and_word_delete() {
    let mut syntax = None;
    let actions: Vec<Action> = "2 * (3 + 4)".chars().map(Action::InsertChar).collect();
    let (buffer, state, closers) = run_actions(&actions, &OutputDestination::Stdout, &mut syntax);
    assert_eq!(buffer.text(), "2 * (3 + 4)");
    assert_eq!(state.cursor(), LineCol::new(0, 11));
    assert_eq!(closers, []);

    let (buffer, state, closers) = run_actions(
        &[
            Action::InsertChar('('),
            Action::InsertChar('f'),
            Action::InsertChar('o'),
            Action::InsertChar('o'),
            Action::DeleteWordBackward,
            Action::InsertChar('b'),
            Action::InsertChar('a'),
            Action::InsertChar('r'),
            Action::InsertChar(')'),
        ],
        &OutputDestination::Stdout,
        &mut syntax,
    );
    assert_eq!(buffer.text(), "(bar)");
    assert_eq!(state.cursor(), LineCol::new(0, 5));
    assert_eq!(closers, []);
}

#[test]
fn test_paste_unbalanced_brackets_and_quotes_verbatim() {
    let mut buffer = TextBuffer::from_text("");
    let mut state = EditorState::new();
    let mut syntax = None;
    let mut closers = Vec::new();

    for sample in ["\"unclosed", " (3 + 4", " [arr", " {obj", " \"a\" (b)"] {
        let changed = handle_paste(&mut buffer, &mut state, &mut syntax, &mut closers, sample)
            .unwrap();
        assert!(changed);
    }

    assert_eq!(
        buffer.text(),
        "\"unclosed (3 + 4 [arr {obj \"a\" (b)"
    );
    assert_eq!(closers, []);
    assert!(!handle_paste(&mut buffer, &mut state, &mut syntax, &mut closers, "").unwrap());
}

#[test]
fn test_paste_normalizes_line_endings_and_replaces_selection() {
    let mut buffer = TextBuffer::from_text("hello world");
    let mut state = EditorState::new();
    state.select_all(&buffer);
    let mut syntax = None;
    let mut closers = Vec::new();

    let changed = handle_paste(
        &mut buffer,
        &mut state,
        &mut syntax,
        &mut closers,
        "a\r\nb\rc\nd",
    )
    .unwrap();
    assert!(changed);
    assert_eq!(buffer.text(), "a\nb\nc\nd");
    assert_eq!(state.cursor(), LineCol::new(3, 1));

    // Single undo restores the whole pre-paste buffer.
    let undone = handle_action(
        Action::Undo,
        &mut buffer,
        &mut state,
        &OutputDestination::Stdout,
        &mut syntax,
        &mut closers,
    )
    .unwrap();
    assert!(undone);
    assert_eq!(buffer.text(), "hello world");
}

#[test]
fn test_paste_inside_autopair_remaps_closer_for_step_over() {
    let mut buffer = TextBuffer::from_text("");
    let mut state = EditorState::new();
    let mut syntax = None;
    let mut closers = Vec::new();

    handle_action(
        Action::InsertChar('('),
        &mut buffer,
        &mut state,
        &OutputDestination::Stdout,
        &mut syntax,
        &mut closers,
    )
    .unwrap();
    assert_eq!(buffer.text(), "()");
    assert_eq!(closers, vec![LineCol::new(0, 1)]);

    handle_paste(&mut buffer, &mut state, &mut syntax, &mut closers, "3 + 4").unwrap();
    assert_eq!(buffer.text(), "(3 + 4)");
    assert_eq!(closers, vec![LineCol::new(0, 6)]);

    handle_action(
        Action::InsertChar(')'),
        &mut buffer,
        &mut state,
        &OutputDestination::Stdout,
        &mut syntax,
        &mut closers,
    )
    .unwrap();
    assert_eq!(buffer.text(), "(3 + 4)");
    assert_eq!(state.cursor(), LineCol::new(0, 7));
    assert_eq!(closers, []);
}
