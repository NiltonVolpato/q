use karet_core::LineCol;
use karet_editor::editing;

use super::*;

#[test]
fn test_new_file_save_and_dirty_lifecycle() {
    let temp_dir = std::env::temp_dir();
    let temp_file = temp_dir.join(format!(
        "qe_test_{}.txt",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));

    let mut buffer = TextBuffer::from_text("");
    assert!(!buffer.is_dirty());

    let edit = editing::insert(LineCol::new(0, 0), None, buffer.version(), "hello world");
    buffer.apply_simple(&edit.change).unwrap();
    assert!(buffer.is_dirty());

    buffer.save(&temp_file).unwrap();
    assert!(!buffer.is_dirty());

    let content = std::fs::read_to_string(&temp_file).unwrap();
    assert_eq!(content.trim(), "hello world");

    let _ = std::fs::remove_file(temp_file);
}

#[test]
fn test_handle_key_press_abort_and_confirm_discard_flow() {
    let cli_args = CliArgs {
        mode: EditorMode::Normal,
        destination: OutputDestination::File(PathBuf::from("test.txt")),
        language: None,
        query: None,
        format: None,
    };
    let mut buffer = TextBuffer::from_text("clean text");
    let mut state = EditorState::new();
    let mut in_confirm_discard = false;
    let mut search = SearchState::default();

    let mut key_ctx = KeyContext {
        in_confirm_discard: &mut in_confirm_discard,
        cli_args: &cli_args,
        buffer: &mut buffer,
        state: &mut state,
        syntax_state: &mut None,
        auto_closers: &mut Vec::new(),
        search: &mut search,
    };

    let res = handle_key_press(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        &mut key_ctx,
    )
    .unwrap();
    assert!(matches!(res, LoopControl::Exit(code) if code == ExitCode::from(1)));
    assert!(!*key_ctx.in_confirm_discard);

    let edit = editing::insert(LineCol::new(0, 0), None, key_ctx.buffer.version(), "dirty ");
    key_ctx.buffer.apply_simple(&edit.change).unwrap();
    assert!(key_ctx.buffer.is_dirty());

    let res = handle_key_press(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        &mut key_ctx,
    )
    .unwrap();
    assert!(matches!(
        res,
        LoopControl::Continue {
            text_changed: false
        }
    ));
    assert!(*key_ctx.in_confirm_discard);

    let res = handle_key_press(
        KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE),
        &mut key_ctx,
    )
    .unwrap();
    assert!(matches!(
        res,
        LoopControl::Continue {
            text_changed: false
        }
    ));
    assert!(!*key_ctx.in_confirm_discard);

    handle_key_press(
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        &mut key_ctx,
    )
    .unwrap();
    assert!(*key_ctx.in_confirm_discard);

    let res = handle_key_press(
        KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE),
        &mut key_ctx,
    )
    .unwrap();
    assert!(matches!(res, LoopControl::Exit(code) if code == ExitCode::from(1)));
}

#[test]
fn test_handle_key_press_prompt_mode_accept_file() {
    let temp_dir = std::env::temp_dir();
    let temp_file = temp_dir.join(format!(
        "qe_prompt_test_{}.txt",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let cli_args = CliArgs {
        mode: EditorMode::Prompt,
        destination: OutputDestination::File(temp_file.clone()),
        language: None,
        query: None,
        format: None,
    };
    let mut buffer = TextBuffer::from_text("commit message");
    let mut state = EditorState::new();
    let mut in_confirm_discard = false;
    let mut search = SearchState::default();

    let mut key_ctx = KeyContext {
        in_confirm_discard: &mut in_confirm_discard,
        cli_args: &cli_args,
        buffer: &mut buffer,
        state: &mut state,
        syntax_state: &mut None,
        auto_closers: &mut Vec::new(),
        search: &mut search,
    };

    let res = handle_key_press(
        KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
        &mut key_ctx,
    )
    .unwrap();
    assert!(matches!(res, LoopControl::Exit(code) if code == ExitCode::SUCCESS));
    assert!(temp_file.exists());
    let _ = std::fs::remove_file(temp_file);
}

#[test]
fn test_handle_key_press_prompt_mode_accept_stdout() {
    let cli_args = CliArgs {
        mode: EditorMode::Prompt,
        destination: OutputDestination::Stdout,
        language: None,
        query: None,
        format: None,
    };
    let mut buffer = TextBuffer::from_text("piped commit message");
    let mut state = EditorState::new();
    let mut in_confirm_discard = false;
    let mut search = SearchState::default();

    let mut key_ctx = KeyContext {
        in_confirm_discard: &mut in_confirm_discard,
        cli_args: &cli_args,
        buffer: &mut buffer,
        state: &mut state,
        syntax_state: &mut None,
        auto_closers: &mut Vec::new(),
        search: &mut search,
    };

    let res = handle_key_press(
        KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
        &mut key_ctx,
    )
    .unwrap();
    assert_eq!(res, LoopControl::AcceptStdout);
}

#[test]
fn test_handle_key_press_view_mode_quit_and_search() {
    let cli_args = CliArgs {
        mode: EditorMode::View,
        destination: OutputDestination::Stdout,
        language: Some("rust".to_owned()),
        query: None,
        format: None,
    };
    let mut buffer = TextBuffer::from_text("fn main() {\n    println!(\"hi\");\n}\n");
    let mut state = EditorState::new();
    let mut in_confirm_discard = false;
    let mut search = SearchState::default();
    let mut syntax_state = None;
    let mut auto_closers = Vec::new();
    let mut key_ctx = KeyContext {
        in_confirm_discard: &mut in_confirm_discard,
        cli_args: &cli_args,
        buffer: &mut buffer,
        state: &mut state,
        syntax_state: &mut syntax_state,
        auto_closers: &mut auto_closers,
        search: &mut search,
    };

    handle_key_press(
        KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE),
        &mut key_ctx,
    )
    .unwrap();
    assert!(key_ctx.search.active);

    for ch in "main".chars() {
        handle_key_press(
            KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE),
            &mut key_ctx,
        )
        .unwrap();
    }
    assert_eq!(key_ctx.search.matches.len(), 1);

    handle_key_press(
        KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
        &mut key_ctx,
    )
    .unwrap();
    assert!(!key_ctx.search.active);
    assert_eq!(key_ctx.search.matches.len(), 1);

    let res = handle_key_press(
        KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE),
        &mut key_ctx,
    )
    .unwrap();
    assert_eq!(res, LoopControl::Exit(ExitCode::SUCCESS));
}

#[test]
fn test_handle_paste_event_modes_and_search() {
    // Prompt mode: multi-line unbalanced paste inserts verbatim without submitting.
    let prompt_args = CliArgs {
        mode: EditorMode::Prompt,
        destination: OutputDestination::Stdout,
        language: None,
        query: None,
        format: None,
    };
    let mut buffer = TextBuffer::from_text("");
    let mut state = EditorState::new();
    let mut in_confirm_discard = false;
    let mut search = SearchState::default();
    let mut syntax_state = None;
    let mut auto_closers = Vec::new();
    let mut key_ctx = KeyContext {
        in_confirm_discard: &mut in_confirm_discard,
        cli_args: &prompt_args,
        buffer: &mut buffer,
        state: &mut state,
        syntax_state: &mut syntax_state,
        auto_closers: &mut auto_closers,
        search: &mut search,
    };

    assert!(handle_paste_event("foo(\"bar\r\n[baz", &mut key_ctx).unwrap());
    assert_eq!(key_ctx.buffer.text(), "foo(\"bar\n[baz");

    // Discard confirmation ignores paste.
    *key_ctx.in_confirm_discard = true;
    assert!(!handle_paste_event("ignored", &mut key_ctx).unwrap());
    assert_eq!(key_ctx.buffer.text(), "foo(\"bar\n[baz");
    *key_ctx.in_confirm_discard = false;

    // View mode ignores paste unless search is active; search uses first line only.
    let view_args = CliArgs {
        mode: EditorMode::View,
        destination: OutputDestination::Stdout,
        language: None,
        query: None,
        format: None,
    };
    let mut view_buf = TextBuffer::from_text("alpha\nbar(\"quoted\ngamma\n");
    let mut view_state = EditorState::new();
    let mut view_discard = false;
    let mut view_search = SearchState::default();
    let mut view_ctx = KeyContext {
        in_confirm_discard: &mut view_discard,
        cli_args: &view_args,
        buffer: &mut view_buf,
        state: &mut view_state,
        syntax_state: &mut None,
        auto_closers: &mut Vec::new(),
        search: &mut view_search,
    };

    assert!(!handle_paste_event("should not insert", &mut view_ctx).unwrap());
    assert_eq!(view_ctx.buffer.text(), "alpha\nbar(\"quoted\ngamma\n");

    view_ctx.search.open();
    assert!(!handle_paste_event("bar(\"quoted\nsecond line", &mut view_ctx).unwrap());
    assert_eq!(view_ctx.search.query, "bar(\"quoted");
    assert_eq!(view_ctx.search.matches.len(), 1);
    assert_eq!(view_ctx.buffer.text(), "alpha\nbar(\"quoted\ngamma\n");
}

#[test]
fn test_stdout_chunk_streaming_parity() {
    let content = "line 1\nline 2 with some words\nline 3\n";
    let buffer = TextBuffer::from_text(content);
    let mut out = Vec::new();
    for chunk in buffer.chunks() {
        out.extend_from_slice(chunk.as_bytes());
    }
    assert_eq!(String::from_utf8(out).unwrap(), content);
}

#[test]
fn test_from_bytes_bom_and_crlf_detection() {
    let mut raw = vec![0xEF, 0xBB, 0xBF];
    raw.extend_from_slice(b"first line\r\nsecond line\r\n");
    let buffer = TextBuffer::from_bytes(&raw).unwrap();
    assert_eq!(buffer.encoding(), karet_text::Encoding::Utf8Bom);
    assert_eq!(buffer.eol(), karet_text::Eol::Crlf);
    assert_eq!(buffer.line_count(), 3);
    assert_eq!(buffer.line(0).unwrap(), "first line");
    assert_eq!(buffer.line(1).unwrap(), "second line");

    let invalid = [0xFF, 0xFE, 0xFD];
    assert!(TextBuffer::from_bytes(&invalid).is_err());
}
