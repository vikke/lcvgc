use super::completion::{CompletionItem, CompletionKind, CompletionProvider};
use crate::ast::clip_arpeggio::PitchedClipKeyword;
use crate::ast::clip_drum::DrumClipKeyword;
use crate::ast::clip_options::ClipOptionKeyword;
use crate::ast::device::DeviceKeyword;
use crate::ast::instrument::InstrumentKeyword;
use crate::ast::keyword::Keyword;
use crate::ast::kit::{KitInstrumentKeyword, KitKeyword};
use crate::ast::playback::PlayTargetKeyword;
use crate::ast::scale::ScaleType;
use crate::ast::scene::SceneKeyword;
use crate::ast::TopLevelKeyword;
use crate::domain::pitch::NoteName;
use crate::engine::registry::Registry;
use crate::midi::port::list_ports;
use crate::parser::scale::parse_scale;

/// カーソル位置のコンテキスト
#[derive(Debug, PartialEq)]
pub enum CompletionContext {
    /// トップレベル（ブロック外）: ブロックキーワードを提案
    TopLevel,
    /// ブロックキーワードの後（名前入力中）: 補完なし
    AfterBlockKeyword,
    /// device ブロック内の行頭
    DeviceBody,
    /// device 内 "port " の後: 実 MIDI ポート名を提案（lcvgc プロセスから取得）
    /// Inside device block after "port ": suggest actual MIDI port names (fetched from lcvgc process)
    DeviceAfterPort,
    /// instrument ブロック内の行頭
    InstrumentBody,
    /// instrument 内 "device " の後: デバイス名を提案
    InstrumentAfterDevice,
    /// instrument 内、または kit 内の楽器の "note " の後: ノート名を提案
    /// After "note " in an instrument or a kit instrument: suggest note names
    InstrumentAfterNote,
    /// instrument 内 数値期待位置: 補完なし
    NumberExpected,
    /// kit ブロック内の行頭
    KitBody,
    /// kit 内 "device " の後: デバイス名を提案
    KitAfterDevice,
    /// kit 内の楽器の `{ }` でプロパティ名を書く位置
    /// Where a property name is written inside the `{ }` of a kit instrument
    KitInstrumentBody,
    /// clip ブロック内の **行頭** (pitched): 楽器名のみを提案する。
    ///
    /// pitched clip の各行は `INSTRUMENT_NAME <element>*` という構造で、
    /// 行頭は instrument 名を書く位置である。音名やコード名は instrument 名の
    /// **あと** にしか書けないため、行頭では出さない。
    ///
    /// At the start of a pitched-clip line, only instrument names are valid.
    /// Note names and chord names appear strictly after the instrument token.
    PitchedClipLineStart {
        /// clip ローカルの `[scale ...]` で確定した (ルート音, スケール種)。
        /// 行頭では使わないが、後続の `PitchedClipAfterInstrument` 判定と
        /// 構造を揃えるため保持する。
        scale: Option<(NoteName, ScaleType)>,
    },
    /// clip ブロック内の **instrument 名直後** (pitched): 音名・コード名を提案する。
    ///
    /// 行頭の instrument 名 (`chord`, `lead`, `bass` 等) を書き終え、空白を
    /// 1 個以上越えた位置。`scale` の解決状態に応じて以下を返す:
    /// - scale が解決できているとき: スケール構成音 7 音 + ダイアトニックコード 7 つ。
    ///   半音階 17 音フォールバックは出さない。
    /// - `None` のとき: 半音階 17 音を提示する。
    ///
    /// **instrument 名は含めない** (本位置では文法的に書けない)。
    ///
    /// Right after an instrument token on a pitched clip line. Instrument
    /// names are excluded here because they cannot legally appear in this
    /// position.
    PitchedClipAfterInstrument {
        /// clip ローカルの `[scale ...]` で確定した (ルート音, スケール種)
        scale: Option<(NoteName, ScaleType)>,
    },
    /// clip ブロック内の行頭（drum）: use/resolution + kit楽器名
    DrumClipBody,
    /// clip 内 "use " の後: キット名を提案
    ClipAfterUse,
    /// scene ブロック内の行頭: clip名 + tempo
    SceneBody,
    /// session ブロック内の行頭: scene名
    SessionBody,
    /// session 内 "[" の後: repeat/loop
    SessionAfterBracket,
    /// "tempo " の後（トップレベル）: 補完なし
    AfterTempo,
    /// "scale " の後: `<root>_<type>` トークン（例: `c_major`）
    AfterScale,
    /// "play " の後: scene名 + session キーワード
    AfterPlay,
    /// "play session " の後: session名
    AfterPlaySession,
    /// "stop " の後: scene名 + session名
    /// After "stop ": scene and session names
    AfterStop,
    /// "pause " / "resume " の後: scene名 + session名 + clip名
    /// After "pause " / "resume ": scene, session, and clip names
    AfterPause,
    /// "mute " / "unmute " の後: clip名
    /// After "mute " / "unmute ": clip names
    AfterMute,
    /// "include " の後: 補完なし
    AfterInclude,
    /// "var " の後: 補完なし
    AfterVar,
    /// clip オプション "[" 内: bars/time/scale（使用済みオプションを除外）と `>>` / `<<`
    /// Clip option inside `[`: bars/time/scale (excluding already used options) and `>>` / `<<`
    ClipOption {
        /// 同じ clip で使用済みのオプション
        /// Options already used in the same clip
        used_options: Vec<ClipOptionKeyword>,
    },
    /// clip オプション "[scale " 内: `<root>_<type>` トークン（例: `c_major`）
    ClipOptionAfterScale,
    /// `arp(` 直後: アルペジオ方向 (up / down / updown / random) を提案
    /// After `arp(`: suggest arpeggio directions.
    AfterArpOpen,
    /// `arp(<direction>:` 直後: 主要音価 (4 / 8 / 16 / 32 / 64) を提案
    /// After `arp(<direction>:`: suggest common step lengths.
    AfterArpColon,
}

/// 位置 `start` から始まるコメントの終わりを返す
///
/// 行コメント `//` は改行の手前まで、ブロックコメント `/* */` は閉じ記号の後まで
/// （ネスト対応）。閉じていないブロックコメントは末尾まで続くとみなす。
///
/// Returns the end of the comment starting at `start`: before the newline for `//`,
/// after the terminator for (nestable) `/* */`. An unterminated block comment runs
/// to the end of the text.
///
/// # Arguments
/// * `bytes` - 対象のテキスト / Text to scan
/// * `start` - 調べる位置 / Position to examine
///
/// # Returns
/// コメントの直後の位置。コメントでなければ `None`
/// The position right after the comment, or `None` if no comment starts there
fn comment_end(bytes: &[u8], start: usize) -> Option<usize> {
    let rest = &bytes[start..];
    if rest.starts_with(b"//") {
        let len = rest.iter().position(|&b| b == b'\n');
        return Some(len.map_or(bytes.len(), |n| start + n));
    }
    if !rest.starts_with(b"/*") {
        return None;
    }
    let mut i = start + 2;
    let mut depth = 1u32;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"/*") {
            depth += 1;
            i += 2;
        } else if bytes[i..].starts_with(b"*/") {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return Some(i);
            }
        } else {
            i += 1;
        }
    }
    Some(bytes.len())
}

/// 位置 `start` から始まる文字列リテラルの終わりを返す
///
/// 閉じていない文字列リテラルは末尾まで続くとみなす。
///
/// Returns the end of the string literal starting at `start`. An unterminated
/// literal runs to the end of the text.
///
/// # Arguments
/// * `bytes` - 対象のテキスト / Text to scan
/// * `start` - 調べる位置 / Position to examine
///
/// # Returns
/// 閉じ `"` の直後の位置。文字列リテラルでなければ `None`
/// The position right after the closing `"`, or `None` if no literal starts there
fn string_end(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes[start] != b'"' {
        return None;
    }
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Some(i + 1),
            b'\\' => i += 2, // エスケープ / escape
            _ => i += 1,
        }
    }
    Some(bytes.len())
}

/// 指定オフセットの時点で閉じていない `{` の位置を、外側から順に返す
///
/// コメントと文字列リテラルの中の括弧は数えない。対応する `{` の無い `}` は無視する。
///
/// Returns the positions of the `{` still open at the offset, outermost first.
/// Braces in comments and string literals are not counted, and a `}` without a
/// matching `{` is ignored.
///
/// # Arguments
/// * `source` - ソース全体 / Whole source
/// * `offset` - カーソルのバイト位置 / Byte offset of the cursor
///
/// # Returns
/// 閉じていない `{` の位置。ブロックの外なら空
/// Positions of the open braces; empty outside any block
pub fn open_braces_at(source: &str, offset: usize) -> Vec<usize> {
    let bytes = &source.as_bytes()[..offset.min(source.len())];
    let mut open = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if let Some(end) = comment_end(bytes, i).or_else(|| string_end(bytes, i)) {
            i = end;
            continue;
        }
        match bytes[i] {
            b'{' => open.push(i),
            b'}' => {
                open.pop();
            }
            _ => {}
        }
        i += 1;
    }
    open
}

/// コメントを空白 1 個に置き換えた文字列を返す
/// Returns the text with each comment replaced by one space
///
/// # Arguments
/// * `text` - 文字列リテラルを含まないテキスト / Text without string literals
///
/// # Returns
/// コメントを除いたテキスト / The text without comments
fn strip_comments(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut stripped = String::with_capacity(text.len());
    let mut code_start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if let Some(end) = comment_end(bytes, i) {
            stripped.push_str(&text[code_start..i]);
            stripped.push(' ');
            code_start = end;
            i = end;
        } else {
            i += 1;
        }
    }
    stripped.push_str(&text[code_start..]);
    stripped
}

/// 行頭の「キーワード + 半角空白」を読み、キーワードと残りに分ける
///
/// 空白がまだ無い（キーワードを入力中の）場合や、未知の語の場合は `None`。
///
/// Splits a leading "keyword + space" into the keyword and the rest.
/// Returns `None` when there is no space yet (the keyword is still being typed)
/// or the word is unknown.
///
/// # Arguments
/// * `text` - 語の先頭から始まる文字列 / Text starting at the word
///
/// # Returns
/// キーワードと、空白 1 個より後の文字列 / The keyword and the text after one space
fn split_keyword<K: Keyword>(text: &str) -> Option<(K, &str)> {
    let (word, rest) = text.split_once(' ')?;
    Some((K::from_keyword(word)?, rest))
}

/// 行頭の「キーワード + 半角空白」のキーワードを返す
/// Returns the keyword of a leading "keyword + space"
///
/// # Arguments
/// * `text` - 語の先頭から始まる文字列 / Text starting at the word
///
/// # Returns
/// キーワード。空白がまだ無い場合や未知の語なら `None`
/// The keyword, or `None` without a following space or for an unknown word
fn leading_keyword<K: Keyword>(text: &str) -> Option<K> {
    split_keyword(text).map(|(keyword, _)| keyword)
}

/// `{` の直前に書かれたブロックのキーワードを返す
///
/// ヘッダは `{` と同じ行の、直前の `{` / `}` より後の部分。clip のオプション `[...]` は除く。
/// `キーワード 名前` の形だけをブロックのヘッダとみなし（名前は省略可）、kit 内の楽器の
/// `bd {` や、1 行で書いた kit の `device d bd {` は対象にしない。
///
/// Returns the keyword of the block opened by the brace. The header is the part of
/// the brace line after any preceding `{` / `}`, without clip options `[...]`. Only
/// `keyword name` (the name may be missing) counts, so a kit instrument such as
/// `bd {`, or `device d bd {` in a single-line kit, does not.
///
/// # Arguments
/// * `source` - ソース全体 / Whole source
/// * `brace_pos` - `{` の位置 / Position of `{`
///
/// # Returns
/// ブロックのキーワード。ブロックのヘッダでなければ `None`。
/// 本体を持たないキーワード（`tempo` など）もそのまま返す
/// The block keyword, or `None` if this is not a block header.
/// Keywords without a body (such as `tempo`) are returned as is
pub fn find_enclosing_block_keyword(source: &str, brace_pos: usize) -> Option<TopLevelKeyword> {
    let mut before = source[..brace_pos].trim_end();
    while before.ends_with(']') {
        before = before[..before.rfind('[')?].trim_end();
    }
    let header = before.rsplit(['\n', '{', '}']).next()?;
    let mut words = header.split_whitespace();
    let keyword = TopLevelKeyword::from_keyword(words.next()?)?;
    let _name = words.next();
    words.next().is_none().then_some(keyword)
}

/// カーソルを囲むトップレベルのブロック
/// The top-level block enclosing the cursor
struct EnclosingBlock {
    /// ブロックのキーワード
    /// Keyword of the block
    keyword: TopLevelKeyword,
    /// ブロックを開く `{` の位置
    /// Position of the `{` opening the block
    brace_pos: usize,
    /// ブロックの中でさらに開いている `{` のうち、最も内側の位置（kit 内の楽器など）
    /// Innermost `{` still open inside the block, such as that of a kit instrument
    nested_brace_pos: Option<usize>,
}

/// カーソルを囲むトップレベルのブロックを探す
///
/// 内側から順に見るので、前のブロックが閉じていなくても、書いている途中のブロックが見つかる。
///
/// Finds the top-level block enclosing the cursor. The search goes from the inside
/// out, so the block being written is found even if an earlier one is unclosed.
///
/// # Arguments
/// * `source` - ソース全体 / Whole source
/// * `open_braces` - 閉じていない `{` の位置（外側から順）/ Open braces, outermost first
///
/// # Returns
/// 囲むブロック。見つからなければ `None` / The enclosing block, or `None`
fn find_enclosing_block(source: &str, open_braces: &[usize]) -> Option<EnclosingBlock> {
    let (index, keyword) = open_braces
        .iter()
        .enumerate()
        .rev()
        .find_map(|(i, &pos)| Some((i, find_enclosing_block_keyword(source, pos)?)))?;
    Some(EnclosingBlock {
        keyword,
        brace_pos: open_braces[index],
        nested_brace_pos: open_braces[index + 1..].last().copied(),
    })
}

/// カーソル位置の行テキスト（行頭からカーソルまで）を取得する
pub fn line_text_to_cursor(source: &str, offset: usize) -> &str {
    let start = source[..offset].rfind('\n').map(|i| i + 1).unwrap_or(0);
    &source[start..offset]
}

/// clip ブロック内に "use " があるかチェック（drum clip 判定）
pub fn clip_has_use(source: &str, brace_pos: usize, cursor_offset: usize) -> bool {
    let block_content = &source[brace_pos + 1..cursor_offset];
    block_content
        .lines()
        .any(|line| leading_keyword(line.trim()) == Some(DrumClipKeyword::Use))
}

/// カーソル位置の補完コンテキストを判定する
pub fn determine_completion_context(source: &str, offset: usize) -> CompletionContext {
    let open_braces = open_braces_at(source, offset);
    let trimmed = line_text_to_cursor(source, offset).trim_start();

    // トップレベル（ブレース外）
    // Top level, outside any brace
    if open_braces.is_empty() {
        return determine_toplevel_context(trimmed);
    }

    let Some(block) = find_enclosing_block(source, &open_braces) else {
        return CompletionContext::TopLevel;
    };

    match block.keyword {
        TopLevelKeyword::Device => determine_device_context(trimmed),
        TopLevelKeyword::Instrument => determine_instrument_context(trimmed),
        TopLevelKeyword::Kit => match block.nested_brace_pos {
            Some(pos) => determine_kit_instrument_context(&source[pos + 1..offset]),
            None => determine_kit_context(trimmed),
        },
        TopLevelKeyword::Clip => determine_clip_context(trimmed, source, block.brace_pos, offset),
        TopLevelKeyword::Scene => determine_scene_context(trimmed),
        TopLevelKeyword::Session => determine_session_context(trimmed),
        // `{ }` の本体を持たないキーワード
        // Keywords without a `{ }` body
        TopLevelKeyword::Tempo
        | TopLevelKeyword::Scale
        | TopLevelKeyword::Var
        | TopLevelKeyword::Include
        | TopLevelKeyword::Play
        | TopLevelKeyword::Stop
        | TopLevelKeyword::Pause
        | TopLevelKeyword::Resume
        | TopLevelKeyword::Mute
        | TopLevelKeyword::Unmute => CompletionContext::TopLevel,
    }
}

/// トップレベルコンテキストを判定する
///
/// 「キーワード + 半角空白」で始まらない間は、キーワード自体の入力中とみなす。
///
/// Determines the context outside any block. Until the line starts with
/// "keyword + space", the keyword itself is considered to be still being typed.
///
/// # Arguments
/// * `trimmed` - 行頭の空白を除いた、カーソルまでの行テキスト
///   / Line text up to the cursor without leading whitespace
///
/// # Returns
/// 判定された `CompletionContext` / The determined context
fn determine_toplevel_context(trimmed: &str) -> CompletionContext {
    let Some((keyword, rest)) = split_keyword::<TopLevelKeyword>(trimmed) else {
        return CompletionContext::TopLevel;
    };

    match keyword {
        TopLevelKeyword::Clip => determine_clip_header_context(rest),
        TopLevelKeyword::Device
        | TopLevelKeyword::Instrument
        | TopLevelKeyword::Kit
        | TopLevelKeyword::Scene
        | TopLevelKeyword::Session => CompletionContext::AfterBlockKeyword,
        TopLevelKeyword::Tempo => CompletionContext::AfterTempo,
        // `<root>_<type>` は 1 トークンなので段階は 1 つだけ
        // `<root>_<type>` is a single token, so there is only one stage
        TopLevelKeyword::Scale => CompletionContext::AfterScale,
        TopLevelKeyword::Var => CompletionContext::AfterVar,
        TopLevelKeyword::Include => CompletionContext::AfterInclude,
        TopLevelKeyword::Play => match leading_keyword(rest) {
            Some(PlayTargetKeyword::Session) => CompletionContext::AfterPlaySession,
            None => CompletionContext::AfterPlay,
        },
        TopLevelKeyword::Stop => CompletionContext::AfterStop,
        TopLevelKeyword::Pause | TopLevelKeyword::Resume => CompletionContext::AfterPause,
        TopLevelKeyword::Mute | TopLevelKeyword::Unmute => CompletionContext::AfterMute,
    }
}

/// clip のヘッダ（`clip ` の後）のコンテキストを判定する
///
/// Determines the context in a clip header, i.e. after `clip `.
///
/// # Arguments
/// * `header` - `clip ` の後からカーソルまでの文字列 / Text from after `clip ` to the cursor
///
/// # Returns
/// 閉じていない `[` の中ならオプションの文脈、それ以外は `AfterBlockKeyword`
/// The option context inside an unclosed `[`, otherwise `AfterBlockKeyword`
fn determine_clip_header_context(header: &str) -> CompletionContext {
    // clip 名の後だけを見る / Only look after the clip name
    let Some((_name, rest)) = header.split_once(' ') else {
        return CompletionContext::AfterBlockKeyword;
    };
    // rest 内の最後の "[" を探し、その後に "]" がなければオプション補完中
    // An option is being typed if no "]" follows the last "[" in rest
    match rest.rfind('[') {
        Some(bracket) if !rest[bracket..].contains(']') => {
            let used_options = extract_used_options(&rest[..bracket]);
            parse_clip_bracket_option(&rest[bracket + 1..], used_options)
        }
        _ => CompletionContext::AfterBlockKeyword,
    }
}

/// device ブロック内のコンテキストを判定する
///
/// 行頭からカーソル位置までのトリム済みテキスト `trimmed` を受け取り、
/// 「port キーワード + 半角空白」で始まる場合は `DeviceAfterPort`（実 MIDI ポート名補完）、
/// そうでない場合は `DeviceBody`（device ブロック内のキーワード補完）を返す。
///
/// # Arguments
/// * `trimmed` - カーソル位置の行頭から先頭空白を除去した文字列
///
/// # Returns
/// 判定された `CompletionContext`
fn determine_device_context(trimmed: &str) -> CompletionContext {
    // "port " (port + 半角空白1個以上) の後ろなら実ポート名補完
    // "port" 単体（後続空白なし）はまだ DeviceBody（port キーワード自体の補完を許容）
    match leading_keyword(trimmed) {
        Some(DeviceKeyword::Port) => CompletionContext::DeviceAfterPort,
        Some(DeviceKeyword::Transport) | None => CompletionContext::DeviceBody,
    }
}

/// instrument ブロック内のコンテキストを判定する
///
/// Determines the context inside an instrument block.
///
/// # Arguments
/// * `trimmed` - 行頭の空白を除いた、カーソルまでの行テキスト
///   / Line text up to the cursor without leading whitespace
///
/// # Returns
/// 判定された `CompletionContext` / The determined context
fn determine_instrument_context(trimmed: &str) -> CompletionContext {
    match leading_keyword(trimmed) {
        Some(InstrumentKeyword::Device) => CompletionContext::InstrumentAfterDevice,
        Some(InstrumentKeyword::Note) => CompletionContext::InstrumentAfterNote,
        Some(
            InstrumentKeyword::Channel
            | InstrumentKeyword::GateNormal
            | InstrumentKeyword::GateStaccato
            | InstrumentKeyword::VelocityNormal
            | InstrumentKeyword::VelocityAccent
            | InstrumentKeyword::VelocityGhost,
        ) => CompletionContext::NumberExpected,
        // "cc alias_name cc_number" - エイリアスやCC番号は自由入力
        // "cc alias_name cc_number" - the alias and CC number are free input
        Some(InstrumentKeyword::Cc) => CompletionContext::AfterBlockKeyword,
        Some(InstrumentKeyword::Var) => CompletionContext::AfterVar,
        None => CompletionContext::InstrumentBody,
    }
}

/// kit 本体（楽器の `{ }` の外）のコンテキストを判定する
///
/// Determines the context in a kit body, outside the `{ }` of its instruments.
///
/// # Arguments
/// * `trimmed` - 行頭の空白を除いた、カーソルまでの行テキスト
///   / Line text up to the cursor without leading whitespace
///
/// # Returns
/// 判定された `CompletionContext` / The determined context
fn determine_kit_context(trimmed: &str) -> CompletionContext {
    match leading_keyword(trimmed) {
        Some(KitKeyword::Device) => CompletionContext::KitAfterDevice,
        None => CompletionContext::KitBody,
    }
}

/// kit 内の楽器の `{ }` のコンテキストを判定する
///
/// プロパティは 1 行に並べて書けるので、行頭ではなく、直前の `{` か `,` より後で
/// 最後に書き終えた語から判定する。それがキーワードなら値を、そうでなければ
/// 次のキーワードを書く位置とみなす。
///
/// Determines the context inside the `{ }` of a kit instrument. Properties may share
/// a line, so the last completed word after the preceding `{` or `,` decides, not the
/// line start: after a keyword its value is expected, otherwise the next keyword.
///
/// # Arguments
/// * `body` - `{` の直後からカーソルまでのテキスト / Text from after `{` to the cursor
///
/// # Returns
/// 判定された `CompletionContext` / The determined context
fn determine_kit_instrument_context(body: &str) -> CompletionContext {
    let body = strip_comments(body);
    let property = body.rsplit(',').next().unwrap_or_default();
    // 最後の空白より後は入力中の語 / The word after the last whitespace is being typed
    let completed = property
        .rfind(char::is_whitespace)
        .map_or("", |end| &property[..end]);
    let last_word = completed.split_whitespace().next_back();
    match last_word.and_then(KitInstrumentKeyword::from_keyword) {
        Some(KitInstrumentKeyword::Note) => CompletionContext::InstrumentAfterNote,
        Some(
            KitInstrumentKeyword::Channel
            | KitInstrumentKeyword::GateNormal
            | KitInstrumentKeyword::GateStaccato
            | KitInstrumentKeyword::VelocityNormal
            | KitInstrumentKeyword::VelocityAccent
            | KitInstrumentKeyword::VelocityGhost,
        ) => CompletionContext::NumberExpected,
        None => CompletionContext::KitInstrumentBody,
    }
}

/// 閉じたブラケット `[...] ` から使用済みオプションキーワードを抽出する
///
/// `>>` / `<<` は重ねて書けるので使用済みに数えない。未知の語も無視する。
///
/// Extracts used option keywords from closed brackets `[...]`.
/// `>>` / `<<` may be repeated and are not counted; unknown words are ignored.
///
/// # Arguments
/// * `text` - 補完中の `[` より前の文字列 / Text before the `[` being completed
///
/// # Returns
/// 出現順の使用済みオプション / Used options in order of appearance
fn extract_used_options(text: &str) -> Vec<ClipOptionKeyword> {
    let mut used = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        if let Some(close) = rest[open..].find(']') {
            let inner = &rest[open + 1..open + close];
            used.extend(
                inner
                    .split_whitespace()
                    .next()
                    .and_then(ClipOptionKeyword::from_keyword),
            );
            rest = &rest[open + close + 1..];
        } else {
            break;
        }
    }
    used
}

/// `[` の後の文字列から clip オプションコンテキストを判定する
/// Determine clip option context from the string after `[`
///
/// # Arguments
/// * `after_bracket` - `[` の後からカーソルまでの文字列 / Text from after `[` to the cursor
/// * `used_options` - 同じ clip で使用済みのオプション / Options already used in the clip
///
/// # Returns
/// `scale ` の後なら `ClipOptionAfterScale`、それ以外は `ClipOption`
/// `ClipOptionAfterScale` after `scale `, otherwise `ClipOption`
fn parse_clip_bracket_option(
    after_bracket: &str,
    used_options: Vec<ClipOptionKeyword>,
) -> CompletionContext {
    match leading_keyword(after_bracket.trim_start()) {
        Some(ClipOptionKeyword::Scale) => CompletionContext::ClipOptionAfterScale,
        Some(ClipOptionKeyword::Bars | ClipOptionKeyword::Time) | None => {
            CompletionContext::ClipOption { used_options }
        }
    }
}

/// 行頭からカーソルまでのテキストを見て、`arp(` 直後 / `arp(<dir>:` 直後を判定する。
///
/// - `arp(` の `(` 以降にカーソル位置で **方向トークンが完成していない** 場合 →
///   `AfterArpOpen`
/// - `arp(<direction>:` の `:` 以降に未確定の数値しか無い場合 → `AfterArpColon`
///
/// それ以外（既に方向や数値が完成している、`)` で閉じている等）は `None`。
///
/// Inspect the line text up to the cursor and decide whether we are right
/// after `arp(` (direction completion) or after `arp(<dir>:` (step length
/// completion).
fn detect_arp_completion(line: &str) -> Option<CompletionContext> {
    // 直近の `arp(` を探す。複数 arp が同じ行にある場合は最後のものを採用。
    let arp_open = format!("{}(", PitchedClipKeyword::Arp.keyword());
    let (_, after_open) = line.rsplit_once(&arp_open)?;
    // すでに `)` で閉じられている場合は補完対象外
    if after_open.contains(')') {
        return None;
    }
    if let Some((_, after_colon)) = after_open.split_once(':') {
        // `:` 以降に英字が現れていれば、音価ではない何かを書いているので補完しない。
        // 書きかけの数値（例: "8"）には補完を出して問題ない。
        // Letters after `:` are not a step length, so offer nothing. A partly
        // typed number is fine.
        if after_colon.chars().any(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        Some(CompletionContext::AfterArpColon)
    } else {
        // `(` の後にまだ `:` が無い → 方向トークンの位置
        // ユーザーが既に方向を書き始めていても、補完候補は同じ 4 件で問題ない。
        Some(CompletionContext::AfterArpOpen)
    }
}

/// clip ブロック内のコンテキストを判定する
fn determine_clip_context(
    trimmed: &str,
    source: &str,
    brace_pos: usize,
    cursor_offset: usize,
) -> CompletionContext {
    // "[" 内のオプション判定
    let line_before = &source[..cursor_offset];
    let last_line_start = line_before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let full_line = &source[last_line_start..cursor_offset];
    if let Some(bracket_pos) = full_line.rfind('[') {
        let in_bracket = &full_line[bracket_pos + 1..];
        // "[" の直後 or "[bars " 等の後
        if !full_line[bracket_pos..].contains(']') {
            let before_bracket = &full_line[..bracket_pos];
            let used_options = extract_used_options(before_bracket);
            return parse_clip_bracket_option(in_bracket, used_options);
        }
    }

    // `arp(` 直後 / `arp(<dir>, ` 直後の判定。clip body 内のどの位置でも有効。
    // Detect `arp(` (suggest direction) or `arp(<dir>, ` (suggest resolution).
    if let Some(arp_ctx) = detect_arp_completion(full_line) {
        return arp_ctx;
    }

    if trimmed.is_empty() {
        if clip_has_use(source, brace_pos, cursor_offset) {
            return CompletionContext::DrumClipBody;
        }
        let scale = extract_clip_local_scale(source, brace_pos);
        return CompletionContext::PitchedClipLineStart { scale };
    }
    match leading_keyword(trimmed) {
        Some(DrumClipKeyword::Use) => return CompletionContext::ClipAfterUse,
        Some(DrumClipKeyword::Resolution) => return CompletionContext::NumberExpected,
        None => {}
    }
    if clip_has_use(source, brace_pos, cursor_offset) {
        CompletionContext::DrumClipBody
    } else {
        // pitched clip 行内: instrument 名を書き終えたか (= カーソルまでに
        // 「最初の非空白トークンの直後の空白」が存在するか) で位置を区別する。
        // 行頭から最初の非空白文字列を取り、その先に空白が現れたら
        // 「instrument 名直後」 (= 音名/コード期待) とみなす。
        //
        // Inside a pitched-clip line: differentiate "line start" vs "after the
        // instrument token" by checking whether the first non-whitespace token
        // is already followed by whitespace at the cursor position.
        let scale = extract_clip_local_scale(source, brace_pos);
        let line_text = full_line.trim_start();
        let after_instrument = line_text
            .find(char::is_whitespace)
            .is_some_and(|i| i < line_text.len());
        if after_instrument {
            CompletionContext::PitchedClipAfterInstrument { scale }
        } else {
            CompletionContext::PitchedClipLineStart { scale }
        }
    }
}

/// clip オープニング行から `[scale ROOT_TYPE]` を抽出する
///
/// `clip name [bars 1] [scale c_minor] {` の `{` 位置 `brace_pos` を受け取り、
/// その手前の `[ ... ]` ブロックを順に走査して `scale` オプションを探す。
/// 複数 `[scale ...]` が書かれた場合は **最後の指定** を優先する
/// (DSL 的にも後勝ち)。パースに失敗 / 未指定なら `None`。
///
/// # Arguments
/// * `source` - ソース全体
/// * `brace_pos` - clip ブロックの `{` の位置
///
/// # Returns
/// 解決した `(NoteName, ScaleType)` または `None`
fn extract_clip_local_scale(source: &str, brace_pos: usize) -> Option<(NoteName, ScaleType)> {
    let header = source[..brace_pos].trim_end();
    // ヘッダ末尾から `[ ... ]` を順に取り出し、`scale ROOT_TYPE` を後勝ちで採用
    let mut found: Option<(NoteName, ScaleType)> = None;
    let mut rest = header;
    while let Some(open) = rest.find('[') {
        let after_open = &rest[open + 1..];
        let close_rel = after_open.find(']')?;
        let inner = after_open[..close_rel].trim();
        if let Some((ClipOptionKeyword::Scale, args)) = split_keyword(inner) {
            // `parse_scale` は "scale ..." 全体を期待するので prefix を再構築
            // `parse_scale` expects the whole "scale ...", so rebuild the prefix
            let candidate = format!("{} {}", TopLevelKeyword::Scale.keyword(), args.trim());
            if let Ok((_, sd)) = parse_scale(&candidate) {
                found = Some((sd.root, sd.scale_type));
            }
        }
        rest = &after_open[close_rel + 1..];
    }
    found
}

/// scene ブロック内のコンテキストを判定する
fn determine_scene_context(trimmed: &str) -> CompletionContext {
    match leading_keyword(trimmed) {
        Some(SceneKeyword::Tempo) => CompletionContext::AfterTempo,
        Some(SceneKeyword::Mute) | None => CompletionContext::SceneBody,
    }
}

/// session ブロック内のコンテキストを判定する
fn determine_session_context(trimmed: &str) -> CompletionContext {
    if trimmed.is_empty() {
        return CompletionContext::SessionBody;
    }
    // "[" の中（repeat/loop）
    if let Some(bracket_pos) = trimmed.rfind('[') {
        if !trimmed[bracket_pos..].contains(']') {
            return CompletionContext::SessionAfterBracket;
        }
    }
    CompletionContext::SessionBody
}

/// 定義済みの device 名の補完候補を返す
/// Returns completions for the defined device names
fn device_name_completions(registry: &Registry) -> Vec<CompletionItem> {
    CompletionProvider::identifier_completions(
        &registry.device_names(),
        TopLevelKeyword::Device.keyword(),
    )
}

/// 定義済みの clip 名の補完候補を返す
/// Returns completions for the defined clip names
fn clip_name_completions(registry: &Registry) -> Vec<CompletionItem> {
    CompletionProvider::identifier_completions(
        &registry.clip_names(),
        TopLevelKeyword::Clip.keyword(),
    )
}

/// 定義済みの scene 名の補完候補を返す
/// Returns completions for the defined scene names
fn scene_name_completions(registry: &Registry) -> Vec<CompletionItem> {
    CompletionProvider::identifier_completions(
        &registry.scene_names(),
        TopLevelKeyword::Scene.keyword(),
    )
}

/// 定義済みの session 名の補完候補を返す
/// Returns completions for the defined session names
fn session_name_completions(registry: &Registry) -> Vec<CompletionItem> {
    CompletionProvider::identifier_completions(
        &registry.session_names(),
        TopLevelKeyword::Session.keyword(),
    )
}

/// 再生単位（scene と session）の名前の補完候補を返す
///
/// 同じ名前の scene と session があれば、scene の候補だけを出す。
///
/// Returns completions for the playback units, i.e. scene and session names.
/// If a scene and a session share a name, only the scene item is listed.
fn playback_target_completions(registry: &Registry) -> Vec<CompletionItem> {
    let mut items = scene_name_completions(registry);
    append_unique_labels(&mut items, session_name_completions(registry));
    items
}

/// コンテキストに基づいて補完候補を生成する
pub fn build_completion_items(ctx: &CompletionContext, registry: &Registry) -> Vec<CompletionItem> {
    match ctx {
        CompletionContext::TopLevel => CompletionProvider::keyword_completions(),

        CompletionContext::AfterBlockKeyword
        | CompletionContext::AfterTempo
        | CompletionContext::AfterVar
        | CompletionContext::NumberExpected => {
            vec![]
        }

        CompletionContext::AfterInclude => {
            // nvim と daemon は実行環境が違い、daemon からは編集中のファイルの周辺が
            // 見えるとは限らない。そのため include パス補完は plugin が担当し、
            // daemon は常に空を返す。
            // nvim and the daemon run in different environments, so the daemon may
            // not see the files around the one being edited. The plugin therefore
            // completes include paths, and the daemon always returns nothing.
            vec![]
        }

        CompletionContext::DeviceBody => CompletionProvider::device_body_completions(),

        CompletionContext::DeviceAfterPort => {
            // 実 MIDI 出力ポート一覧を補完候補として返す。`list_ports()` は環境
            // 依存の I/O を含むため、ALSA 等が見えない CI などでは Err になる
            // 場合がある。Err 時は空 vec を返してフォールバックする(補完が出ない
            // だけで他機能には影響しない)。
            //
            // Returns the system MIDI output ports as completion candidates. The
            // `list_ports()` call may fail in environments without ALSA/midir
            // (e.g. CI runners); we silently fall back to an empty list so other
            // completion paths remain unaffected.
            let ports = list_ports().unwrap_or_default();
            CompletionProvider::midi_port_completions(&ports)
        }

        CompletionContext::InstrumentBody => CompletionProvider::instrument_body_completions(),

        CompletionContext::InstrumentAfterDevice => device_name_completions(registry),

        CompletionContext::InstrumentAfterNote => CompletionProvider::note_completions(),

        CompletionContext::KitBody => CompletionProvider::kit_body_completions(),

        CompletionContext::KitAfterDevice => device_name_completions(registry),

        CompletionContext::KitInstrumentBody => CompletionProvider::kit_instrument_completions(),

        CompletionContext::PitchedClipLineStart { .. } => {
            // 行頭は instrument 名だけが書ける位置。音名/コードは出さない。
            // Only instrument names are valid here; note names and chord names
            // cannot appear at the start of a pitched-clip line.
            CompletionProvider::identifier_completions(
                &registry.instrument_names(),
                TopLevelKeyword::Instrument.keyword(),
            )
        }

        CompletionContext::PitchedClipAfterInstrument { scale } => {
            // instrument 名を書き終えた位置: 音名/コードのみを提示する。
            // instrument 名は本位置では文法的に書けないため候補に含めない。
            //
            // Scale resolution: clip-local `[scale ...]` > registry top-level
            // `scale` > unresolved. When resolved, return in-scale notes (7) +
            // diatonic chords (7); otherwise fall back to chromatic 17 notes.
            // In both cases every root × every chord suffix follows (sort_text `3_`),
            // skipping labels already offered as diatonic chords.
            //
            // scale 解決時は構成音 7 + ダイアトニック 7、未解決時は単音 17。
            // どちらの場合も、その後に「根音 × 全種類」のコード名を続ける
            // （ダイアトニックと同じラベルは重複させない）。
            let resolved_scale: Option<(NoteName, ScaleType)> =
                scale.or_else(|| registry.scale().map(|s| (s.root, s.scale_type)));

            let mut items = Vec::new();
            if let Some((root, scale_type)) = resolved_scale {
                items.extend(CompletionProvider::scale_note_completions(root, scale_type));
                items.extend(CompletionProvider::diatonic_completions(root, scale_type));
            } else {
                items.extend(CompletionProvider::note_completions());
            }
            append_unique_labels(&mut items, CompletionProvider::chord_completions());
            items
        }

        CompletionContext::DrumClipBody => {
            let mut items = CompletionProvider::drum_clip_body_completions();
            // kit の楽器名を候補に追加
            for kit in registry.kits().values() {
                for inst in &kit.instruments {
                    items.push(CompletionItem {
                        label: inst.name.clone(),
                        detail: Some(format!(
                            "kit instrument (ch{})",
                            inst.channel.as_one_based()
                        )),
                        kind: CompletionKind::Identifier,
                        sort_text: None,
                    });
                }
            }
            items
        }

        CompletionContext::ClipAfterUse => CompletionProvider::identifier_completions(
            &registry.kit_names(),
            TopLevelKeyword::Kit.keyword(),
        ),

        CompletionContext::SceneBody => {
            let mut items = clip_name_completions(registry);
            items.extend(CompletionProvider::scene_body_keyword_completions());
            items
        }

        CompletionContext::SessionBody => scene_name_completions(registry),

        CompletionContext::SessionAfterBracket => {
            CompletionProvider::session_entry_option_completions()
        }

        CompletionContext::AfterScale => CompletionProvider::scale_completions(),

        CompletionContext::AfterPlay => {
            let mut items = scene_name_completions(registry);
            items.extend(CompletionProvider::play_keyword_completions());
            items
        }

        CompletionContext::AfterPlaySession => session_name_completions(registry),

        CompletionContext::AfterStop => playback_target_completions(registry),

        CompletionContext::AfterPause => {
            let mut items = playback_target_completions(registry);
            append_unique_labels(&mut items, clip_name_completions(registry));
            items
        }

        CompletionContext::AfterMute => clip_name_completions(registry),

        CompletionContext::ClipOption { ref used_options } => {
            CompletionProvider::clip_option_completions(used_options)
        }

        CompletionContext::ClipOptionAfterScale => CompletionProvider::scale_completions(),

        CompletionContext::AfterArpOpen => CompletionProvider::arpeggio_direction_completions(),

        CompletionContext::AfterArpColon => CompletionProvider::arpeggio_step_completions(),
    }
}

/// カーソル位置周辺の識別子を抽出する
pub fn word_at_offset(source: &str, offset: usize) -> Option<String> {
    if offset > source.len() {
        return None;
    }
    let bytes = source.as_bytes();
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';

    let mut start = offset;
    while start > 0 && is_ident(bytes[start - 1]) {
        start -= 1;
    }
    let mut end = offset;
    while end < bytes.len() && is_ident(bytes[end]) {
        end += 1;
    }
    if start == end {
        None
    } else {
        Some(source[start..end].to_string())
    }
}

/// バイトオフセットから (行番号, 列番号) のタプルへ変換する
/// tower-lsp 非依存のピュア実装
pub fn offset_to_line_col(source: &str, offset: usize) -> (u32, u32) {
    let mut line = 0u32;
    let mut col = 0u32;
    for (i, ch) in source.char_indices() {
        if i >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 0;
        } else {
            col += 1;
        }
    }
    (line, col)
}

/// `extra` のうち、`items` にまだ無いラベルの候補だけを `items` の末尾に追加する。
/// ダイアトニックコードと全種類コード、同名の scene / session / clip などで、
/// 同じラベルが二重に出ないようにするために使う。
///
/// Appends the items of `extra` whose labels are not yet in `items`.
/// Used so that the same label is not listed twice, e.g. a diatonic chord and the same
/// all-suffix chord, or a scene, session, and clip sharing a name.
///
/// # Arguments
/// * `items` - 追加先の補完候補 / Destination completion items
/// * `extra` - 追加したい補完候補 / Completion items to append
fn append_unique_labels(items: &mut Vec<CompletionItem>, extra: Vec<CompletionItem>) {
    let existing: std::collections::HashSet<String> =
        items.iter().map(|i| i.label.clone()).collect();
    items.extend(extra.into_iter().filter(|i| !existing.contains(&i.label)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offset_to_line_col_start() {
        let (line, col) = offset_to_line_col("hello\nworld", 0);
        assert_eq!(line, 0);
        assert_eq!(col, 0);
    }

    #[test]
    fn offset_to_line_col_second_line() {
        let (line, col) = offset_to_line_col("hello\nworld", 6);
        assert_eq!(line, 1);
        assert_eq!(col, 0);
    }

    #[test]
    fn offset_to_line_col_middle_second_line() {
        let (line, col) = offset_to_line_col("hello\nworld", 9);
        assert_eq!(line, 1);
        assert_eq!(col, 3);
    }

    #[test]
    fn offset_to_line_col_end() {
        let (line, col) = offset_to_line_col("hello\nworld", 11);
        assert_eq!(line, 1);
        assert_eq!(col, 5);
    }

    #[test]
    fn offset_to_line_col_empty() {
        let (line, col) = offset_to_line_col("", 0);
        assert_eq!(line, 0);
        assert_eq!(col, 0);
    }

    // --- open_braces_at tests ---

    #[test]
    fn open_braces_no_braces() {
        assert!(open_braces_at("tempo 120", 9).is_empty());
    }

    #[test]
    fn open_braces_inside_block() {
        let src = "device synth {\n  port \"IAC\"\n}";
        assert_eq!(open_braces_at(src, 20), [13]);
    }

    #[test]
    fn open_braces_after_block() {
        let src = "device synth {\n  port \"IAC\"\n}";
        assert!(open_braces_at(src, src.len()).is_empty());
    }

    /// 内側の `{ }` を閉じると、外側の `{` だけが残る。
    /// Closing the inner `{ }` leaves only the outer `{`.
    #[test]
    fn open_braces_nested() {
        let src = "kit k { bd { } ";
        assert_eq!(open_braces_at(src, 12), [6, 11]);
        assert_eq!(open_braces_at(src, src.len()), [6]);
    }

    /// 対応する `{` の無い `}` は、後のブロックに影響しない。
    /// An unmatched `}` does not affect later blocks.
    #[test]
    fn open_braces_ignores_unmatched_close() {
        assert_eq!(open_braces_at("}\nkit k { ", 10), [8]);
    }

    #[test]
    fn open_braces_skips_line_comment() {
        let src = "// {\ndevice synth {\n}";
        assert!(open_braces_at(src, src.len()).is_empty());
    }

    #[test]
    fn open_braces_skips_block_comment() {
        let src = "/* { /* { */ { */ device synth {\n}";
        assert!(open_braces_at(src, src.len()).is_empty());
    }

    #[test]
    fn open_braces_skips_string() {
        let src = "device synth {\n  port \"{}\"\n}";
        assert!(open_braces_at(src, src.len()).is_empty());
    }

    /// 閉じていないコメントや文字列は末尾まで続く。
    /// Unterminated comments and strings run to the end.
    #[test]
    fn open_braces_unterminated_comment_and_string() {
        for src in ["/* あ{", "\"あ{", "\"\\"] {
            assert!(open_braces_at(src, src.len()).is_empty(), "{src}");
        }
    }

    // --- strip_comments tests ---

    /// コメントは空白になり、改行と日本語は残る。
    /// Comments become a space; newlines and non-ASCII text are kept.
    #[test]
    fn strip_comments_replaces_with_space() {
        assert_eq!(strip_comments("a // 音\nb /* 高 */ c"), "a  \nb   c");
        assert_eq!(strip_comments("音 /* 閉じない"), "音  ");
    }

    // --- find_enclosing_block_keyword tests ---

    #[test]
    fn find_block_keyword_device() {
        let src = "device synth {";
        assert_eq!(
            find_enclosing_block_keyword(src, 13),
            Some(TopLevelKeyword::Device)
        );
    }

    #[test]
    fn find_block_keyword_clip_with_options() {
        let src = "clip bass_a [bars 1] {";
        assert_eq!(
            find_enclosing_block_keyword(src, 21),
            Some(TopLevelKeyword::Clip)
        );
    }

    #[test]
    fn find_block_keyword_scene() {
        let src = "scene intro {";
        assert_eq!(
            find_enclosing_block_keyword(src, 12),
            Some(TopLevelKeyword::Scene)
        );
    }

    #[test]
    fn find_block_keyword_session() {
        let src = "session main {";
        assert_eq!(
            find_enclosing_block_keyword(src, 13),
            Some(TopLevelKeyword::Session)
        );
    }

    #[test]
    fn find_block_keyword_clip_with_multiple_options() {
        let src = "clip bass_a [bars 1] [scale c_minor] {";
        assert_eq!(
            find_enclosing_block_keyword(src, src.len() - 1),
            Some(TopLevelKeyword::Clip)
        );
    }

    /// 前のブロックと同じ行に書いたブロックも判別できる。
    /// A block on the same line as the previous one is recognized.
    #[test]
    fn find_block_keyword_after_closed_block_on_same_line() {
        let src = "scene a { x } session main {";
        assert_eq!(
            find_enclosing_block_keyword(src, src.len() - 1),
            Some(TopLevelKeyword::Session)
        );
    }

    /// kit 内の楽器の `{` はブロックのヘッダではない。
    /// The `{` of a kit instrument is not a block header.
    #[test]
    fn find_block_keyword_kit_instrument_is_none() {
        for src in ["kit k {\n  bd {", "kit k { device d bd {"] {
            assert_eq!(find_enclosing_block_keyword(src, src.len() - 1), None);
        }
    }

    // --- determine_completion_context tests ---

    #[test]
    fn ctx_toplevel_empty() {
        assert_eq!(
            determine_completion_context("", 0),
            CompletionContext::TopLevel
        );
    }

    #[test]
    fn ctx_toplevel_newline() {
        assert_eq!(
            determine_completion_context("tempo 120\n", 10),
            CompletionContext::TopLevel
        );
    }

    #[test]
    fn ctx_after_device_keyword() {
        let src = "device ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::AfterBlockKeyword
        );
    }

    #[test]
    fn ctx_after_tempo_keyword() {
        let src = "tempo ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::AfterTempo
        );
    }

    #[test]
    fn ctx_after_scale_keyword() {
        let src = "scale ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::AfterScale
        );
    }

    #[test]
    fn ctx_after_scale_while_typing_token() {
        // `<root>_<type>` は 1 トークンなので、入力途中も AfterScale のまま
        // `<root>_<type>` is a single token, so typing it stays in AfterScale
        for src in ["scale c", "scale cs_", "scale c_mi"] {
            assert_eq!(
                determine_completion_context(src, src.len()),
                CompletionContext::AfterScale,
                "failed for: {}",
                src
            );
        }
    }

    #[test]
    fn ctx_after_play() {
        let src = "play ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::AfterPlay
        );
    }

    #[test]
    fn ctx_after_play_session() {
        let src = "play session ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::AfterPlaySession
        );
    }

    #[test]
    fn ctx_after_stop() {
        let src = "stop ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::AfterStop
        );
    }

    #[test]
    fn ctx_after_include() {
        let src = "include ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::AfterInclude
        );
    }

    #[test]
    fn ctx_after_var() {
        let src = "var ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::AfterVar
        );
    }

    #[test]
    fn ctx_device_body() {
        let src = "device synth {\n  ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::DeviceBody
        );
    }

    #[test]
    fn ctx_instrument_body() {
        let src = "instrument bass {\n  ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::InstrumentBody
        );
    }

    #[test]
    fn ctx_instrument_after_device() {
        let src = "instrument bass {\n  device ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::InstrumentAfterDevice
        );
    }

    #[test]
    fn ctx_instrument_after_note() {
        let src = "instrument bd {\n  note ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::InstrumentAfterNote
        );
    }

    #[test]
    fn ctx_instrument_after_channel() {
        let src = "instrument bass {\n  channel ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::NumberExpected
        );
    }

    #[test]
    fn ctx_instrument_after_gate_normal() {
        let src = "instrument bass {\n  gate_normal ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::NumberExpected
        );
    }

    #[test]
    fn ctx_kit_body() {
        let src = "kit tr808 {\n  ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::KitBody
        );
    }

    #[test]
    fn ctx_kit_after_device() {
        let src = "kit tr808 {\n  device ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::KitAfterDevice
        );
    }

    /// 行頭 (instrument 名期待位置) では PitchedClipLineStart を返す。
    /// bars だけの clip は scale 未確定 → None。
    #[test]
    fn ctx_pitched_clip_line_start() {
        let src = "clip bass_a [bars 1] {\n  ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::PitchedClipLineStart { scale: None }
        );
    }

    /// clip-local `[scale c_major]` が PitchedClipLineStart に伝搬する
    #[test]
    fn ctx_pitched_clip_line_start_with_clip_local_scale_c_major() {
        let src = "clip x [scale c_major] {\n  ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::PitchedClipLineStart {
                scale: Some((NoteName::C, ScaleType::Major))
            }
        );
    }

    /// clip-local `[bars N] [scale d_minor]` 順でも scale が拾える (後勝ち)
    #[test]
    fn ctx_pitched_clip_line_start_with_bars_then_scale_d_minor() {
        let src = "clip x [bars 8] [scale d_minor] {\n  ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::PitchedClipLineStart {
                scale: Some((NoteName::D, ScaleType::Minor))
            }
        );
    }

    /// 同じ clip ヘッダに複数 `[scale ...]` がある場合は後勝ち
    #[test]
    fn ctx_pitched_clip_line_start_last_scale_wins() {
        let src = "clip x [scale c_major] [scale a_minor] {\n  ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::PitchedClipLineStart {
                scale: Some((NoteName::A, ScaleType::Minor))
            }
        );
    }

    /// `chord ` のように instrument 名 + 空白が書かれた状態は
    /// PitchedClipAfterInstrument (音名/コードを期待) を返す。
    /// instrument 名が混ざるのは行頭のみで、ここでは出さない。
    #[test]
    fn ctx_pitched_clip_after_instrument_when_instrument_then_space() {
        let src = "clip x [scale d_minor] {\n  chord ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::PitchedClipAfterInstrument {
                scale: Some((NoteName::D, ScaleType::Minor))
            }
        );
    }

    /// 音名を 1 つ書いた後 (`chord dm:4:1 `) も PitchedClipAfterInstrument のまま。
    /// 同じ instrument 名上で複数音/複数コードが続く文法に対応する。
    #[test]
    fn ctx_pitched_clip_after_instrument_continues_for_subsequent_tokens() {
        let src = "clip x [scale d_minor] {\n  chord dm:4:1 ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::PitchedClipAfterInstrument {
                scale: Some((NoteName::D, ScaleType::Minor))
            }
        );
    }

    /// instrument 名を書き途中 (`cho`) は行頭扱いのまま (まだ空白を越えていない)。
    /// この段階では instrument 名候補の絞り込みを期待する。
    #[test]
    fn ctx_pitched_clip_line_start_while_typing_instrument_name() {
        let src = "clip x [scale d_minor] {\n  cho";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::PitchedClipLineStart {
                scale: Some((NoteName::D, ScaleType::Minor))
            }
        );
    }

    #[test]
    fn ctx_drum_clip_body() {
        let src = "clip drums_a [bars 1] {\n  use tr808\n  resolution 16\n  ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::DrumClipBody
        );
    }

    #[test]
    fn ctx_clip_after_use() {
        let src = "clip drums_a [bars 1] {\n  use ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::ClipAfterUse
        );
    }

    #[test]
    fn ctx_scene_body() {
        let src = "scene intro {\n  ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::SceneBody
        );
    }

    #[test]
    fn ctx_scene_after_tempo() {
        let src = "scene buildup {\n  tempo ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::AfterTempo
        );
    }

    #[test]
    fn ctx_session_body() {
        let src = "session main {\n  ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::SessionBody
        );
    }

    #[test]
    fn ctx_session_after_bracket() {
        let src = "session main {\n  intro [";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::SessionAfterBracket
        );
    }

    #[test]
    fn ctx_clip_option() {
        // トップレベルで "clip name [" → ClipOption（使用済みなし）
        let src = "clip bass_a [";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::ClipOption {
                used_options: vec![]
            }
        );
    }

    #[test]
    fn ctx_clip_option_inside_body() {
        // 前の clip が閉じた後、新しい clip のトップレベル "[" → ClipOption（使用済みなし）
        let src = "clip bass_a [bars 1] {\n  bass c:3:8\n}\nclip lead_a [";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::ClipOption {
                used_options: vec![]
            }
        );
    }

    #[test]
    fn ctx_toplevel_clip_option_scale() {
        // トップレベルで "clip name [scale " → ClipOptionAfterScale
        let src = "clip bass_a [scale ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::ClipOptionAfterScale
        );
    }

    #[test]
    fn ctx_toplevel_clip_option_scale_while_typing_token() {
        // トップレベルで "clip name [scale c_" → ClipOptionAfterScale のまま
        let src = "clip bass_a [scale c_";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::ClipOptionAfterScale
        );
    }

    #[test]
    fn ctx_toplevel_clip_after_closed_bracket() {
        // ブラケットが閉じている場合は AfterBlockKeyword
        let src = "clip bass_a [bars 4] ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::AfterBlockKeyword
        );
    }

    #[test]
    fn ctx_toplevel_clip_option_after_bars() {
        // [bars 4] の後に [ → bars が除外される
        let src = "clip bass_a [bars 4] [";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::ClipOption {
                used_options: vec![ClipOptionKeyword::Bars]
            }
        );
    }

    #[test]
    fn ctx_toplevel_clip_option_after_scale() {
        // [scale c_major] の後に [ → scale が除外される
        let src = "clip bass_a [scale c_major] [";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::ClipOption {
                used_options: vec![ClipOptionKeyword::Scale]
            }
        );
    }

    #[test]
    fn ctx_toplevel_clip_option_after_bars_and_scale() {
        // [bars 4] [scale c_major] の後に [ → bars と scale が除外される
        let src = "clip bass_a [bars 4] [scale c_major] [";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::ClipOption {
                used_options: vec![ClipOptionKeyword::Bars, ClipOptionKeyword::Scale]
            }
        );
    }

    // --- word_at_offset tests ---

    #[test]
    fn word_at_offset_middle() {
        assert_eq!(word_at_offset("hello world", 2), Some("hello".into()));
    }

    #[test]
    fn word_at_offset_none_on_space() {
        // offset 1 in "a b" is space, but backward search finds 'a'
        // Use a string where space is surrounded by spaces
        assert_eq!(word_at_offset(" a ", 0), None);
    }

    // --- DeviceAfterPort context tests ---

    #[test]
    fn device_body_after_port_keyword_is_device_after_port() {
        // device foo {
        //   port <カーソル>
        //
        let src = "device foo {\n  port \n}";
        let offset = src.find("port ").unwrap() + "port ".len();
        let ctx = determine_completion_context(src, offset);
        assert_eq!(ctx, CompletionContext::DeviceAfterPort);
    }

    #[test]
    fn device_body_at_line_start_is_device_body() {
        let src = "device foo {\n  \n}";
        let offset = src.find("\n  ").unwrap() + 3; // 行頭の空白後
        let ctx = determine_completion_context(src, offset);
        assert_eq!(ctx, CompletionContext::DeviceBody);
    }

    #[test]
    fn device_body_with_partial_port_keyword_is_device_body() {
        // "p" だけ書いた状態は DeviceBody（port キーワード補完が出る位置）
        let src = "device foo {\n  p\n}";
        let offset = src.find("\n  p").unwrap() + 4; // "p" の直後
        let ctx = determine_completion_context(src, offset);
        assert_eq!(ctx, CompletionContext::DeviceBody);
    }

    /// `arp(` 直後では AfterArpOpen コンテキストになる。
    /// After `arp(` the context must be AfterArpOpen.
    #[test]
    fn ctx_after_arp_open() {
        let src = "clip arp_clip [bars 1] {\n  bass cm arp(";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::AfterArpOpen
        );
    }

    /// `arp(   ` のような空白後でも AfterArpOpen のまま。
    /// AfterArpOpen still applies after whitespace.
    #[test]
    fn ctx_after_arp_open_with_whitespace() {
        let src = "clip arp_clip [bars 1] {\n  bass cm arp(  ";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::AfterArpOpen
        );
    }

    /// `arp(up:` 直後では AfterArpColon コンテキストになる。
    /// After `arp(<dir>:` the context must be AfterArpColon.
    #[test]
    fn ctx_after_arp_colon() {
        let src = "clip arp_clip [bars 1] {\n  bass cm arp(up:";
        assert_eq!(
            determine_completion_context(src, src.len()),
            CompletionContext::AfterArpColon
        );
    }

    /// `:` の後に空白や書きかけの数値があっても AfterArpColon。
    /// AfterArpColon applies with trailing space or a partly typed number.
    #[test]
    fn ctx_after_arp_colon_with_space_or_digits() {
        for tail in ["arp(random: ", "arp(random:1", "arp( up : 16"] {
            let src = format!("clip arp_clip [bars 1] {{\n  bass cm {tail}");
            assert_eq!(
                determine_completion_context(&src, src.len()),
                CompletionContext::AfterArpColon,
                "{tail}"
            );
        }
    }

    /// §8.6: SceneBody 文脈の補完候補に `mute` キーワードが含まれる
    /// §8.6: SceneBody completions include the `mute` keyword for scene-internal initial mute
    #[test]
    fn build_completion_items_for_scene_body_includes_mute_keyword() {
        let ctx = CompletionContext::SceneBody;
        let registry = Registry::new();
        let items = build_completion_items(&ctx, &registry);
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert!(
            labels.contains(&"mute"),
            "SceneBody completions should include `mute` (§8.6). got: {labels:?}"
        );
        assert!(
            labels.contains(&"tempo"),
            "SceneBody completions should still include `tempo`. got: {labels:?}"
        );
    }

    /// AfterArpOpen の補完候補は up/down/updown/random の 4 件。
    /// AfterArpOpen returns the four direction completions.
    #[test]
    fn build_completion_items_for_after_arp_open_returns_directions() {
        let ctx = CompletionContext::AfterArpOpen;
        let registry = Registry::new();
        let items = build_completion_items(&ctx, &registry);
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert!(labels.contains(&"up"));
        assert!(labels.contains(&"down"));
        assert!(labels.contains(&"updown"));
        assert!(labels.contains(&"random"));
        assert_eq!(labels.len(), 4);
    }

    /// AfterArpColon の補完候補は主要音価 (4, 8, 16, 32, 64)。
    /// AfterArpColon returns the common step lengths.
    #[test]
    fn build_completion_items_for_after_arp_colon_returns_steps() {
        let ctx = CompletionContext::AfterArpColon;
        let registry = Registry::new();
        let items = build_completion_items(&ctx, &registry);
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["4", "8", "16", "32", "64"]);
    }

    /// 行頭 (PitchedClipLineStart) の候補は **registry に登録された
    /// instrument 名のみ**。音名・コード名・半音階フォールバックは含まない。
    /// At the line start, completions are exclusively instrument identifiers.
    #[test]
    fn build_pitched_clip_line_start_returns_only_instrument_names() {
        use crate::ast::device::DeviceDef;
        use crate::ast::instrument::InstrumentDef;
        use crate::ast::Block;
        use crate::domain::channel::MidiChannel;

        let ctx = CompletionContext::PitchedClipLineStart {
            scale: Some((NoteName::D, ScaleType::Minor)),
        };
        let mut registry = Registry::new();
        registry.register_block(Block::Device(DeviceDef {
            name: "dev".to_string(),
            port: "p".to_string(),
            transport: true,
        }));
        for name in ["chord", "lead", "bass"] {
            registry.register_block(Block::Instrument(InstrumentDef {
                name: name.to_string(),
                device: "dev".to_string(),
                channel: MidiChannel::from_one_based(1).unwrap(),
                note: None,
                gate_normal: None,
                gate_staccato: None,
                velocity_normal: None,
                velocity_accent: None,
                velocity_ghost: None,
                cc_mappings: vec![],
                local_vars: vec![],
                unresolved: Default::default(),
            }));
        }
        let items = build_completion_items(&ctx, &registry);

        // すべて instrument 識別子で構成される
        let labels: std::collections::HashSet<&str> =
            items.iter().map(|i| i.label.as_str()).collect();
        assert!(labels.contains("chord"));
        assert!(labels.contains("lead"));
        assert!(labels.contains("bass"));
        // 音名/コード名/半音階フォールバックは出ない
        assert!(items.iter().all(|i| i.kind != CompletionKind::NoteName));
        assert!(items.iter().all(|i| i.kind != CompletionKind::ChordName));
    }

    /// `chord ` の続き (PitchedClipAfterInstrument) では
    /// **instrument 名は候補に含めない**。これが本修正の本丸。
    /// After the instrument token, instrument names must not be suggested.
    #[test]
    fn build_pitched_clip_after_instrument_excludes_instrument_names() {
        use crate::ast::device::DeviceDef;
        use crate::ast::instrument::InstrumentDef;
        use crate::ast::Block;
        use crate::domain::channel::MidiChannel;

        let ctx = CompletionContext::PitchedClipAfterInstrument {
            scale: Some((NoteName::D, ScaleType::Minor)),
        };
        let mut registry = Registry::new();
        registry.register_block(Block::Device(DeviceDef {
            name: "dev".to_string(),
            port: "p".to_string(),
            transport: true,
        }));
        for name in ["chord", "lead", "bass"] {
            registry.register_block(Block::Instrument(InstrumentDef {
                name: name.to_string(),
                device: "dev".to_string(),
                channel: MidiChannel::from_one_based(1).unwrap(),
                note: None,
                gate_normal: None,
                gate_staccato: None,
                velocity_normal: None,
                velocity_accent: None,
                velocity_ghost: None,
                cc_mappings: vec![],
                local_vars: vec![],
                unresolved: Default::default(),
            }));
        }
        let items = build_completion_items(&ctx, &registry);
        let labels: std::collections::HashSet<&str> =
            items.iter().map(|i| i.label.as_str()).collect();
        for name in ["chord", "lead", "bass"] {
            assert!(
                !labels.contains(name),
                "instrument name `{name}` must not appear after the instrument token"
            );
        }
        // 代わりに音名/コードは出る
        assert!(items.iter().any(|i| i.kind == CompletionKind::NoteName));
        assert!(items.iter().any(|i| i.kind == CompletionKind::ChordName));
    }

    /// instrument 名直後 (clip-local scale) の候補は、スケール構成音 7 音 (`0_`)・
    /// ダイアトニックコード 7 つ (`1_`)・根音 × 全種類のコード名 (`3_`) で構成され、
    /// 半音階フォールバックは含まれない。
    #[test]
    fn build_pitched_clip_after_instrument_with_clip_local_scale_includes_scale_notes_and_diatonic()
    {
        let ctx = CompletionContext::PitchedClipAfterInstrument {
            scale: Some((NoteName::C, ScaleType::Major)),
        };
        let registry = Registry::new();
        let items = build_completion_items(&ctx, &registry);

        // c major 構成音 (sortText "0_*") が7つ
        let scale_notes: Vec<&str> = items
            .iter()
            .filter(|i| i.sort_text.as_deref().is_some_and(|s| s.starts_with("0_")))
            .map(|i| i.label.as_str())
            .collect();
        assert_eq!(scale_notes, vec!["c", "d", "e", "f", "g", "a", "b"]);

        // ダイアトニックコード (sortText "1_*") が7つ
        let chords: Vec<&str> = items
            .iter()
            .filter(|i| i.sort_text.as_deref().is_some_and(|s| s.starts_with("1_")))
            .map(|i| i.label.as_str())
            .collect();
        assert_eq!(
            chords,
            vec!["cM", "dm", "em", "fM", "gM", "am", "bdim"],
            "diatonic chords expected 7, got {chords:?}"
        );

        // 根音 × 全種類のコード名 (sortText "3_*") も出る。
        // ダイアトニックと同じラベルは重複させない (408 - 7 = 401)。
        let all_chords: Vec<&str> = items
            .iter()
            .filter(|i| i.sort_text.as_deref().is_some_and(|s| s.starts_with("3_")))
            .map(|i| i.label.as_str())
            .collect();
        assert_eq!(all_chords.len(), 17 * 24 - 7);
        assert!(all_chords.contains(&"csus4"));
        assert!(
            !all_chords.contains(&"dm"),
            "diatonic label must not be duplicated"
        );

        // ラベルの重複が無い
        let unique: std::collections::HashSet<&str> =
            items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(unique.len(), items.len(), "labels must be unique");

        // 半音階フォールバック (sortText "2_*") は出さない
        let chromatic_count = items
            .iter()
            .filter(|i| i.sort_text.as_deref().is_some_and(|s| s.starts_with("2_")))
            .count();
        assert_eq!(
            chromatic_count, 0,
            "scale が解決できているときは半音階フォールバックを出さない"
        );

        // NoteName kind の候補もスケール構成音 7 つだけ
        let note_kind_count = items
            .iter()
            .filter(|i| i.kind == CompletionKind::NoteName)
            .count();
        assert_eq!(
            note_kind_count, 7,
            "scale 解決時の NoteName 候補は構成音 7 つのみ"
        );
    }

    /// clip-local scale が無い場合は registry (top-level scale) にフォールバックする。
    /// (top-level scale が解決できているので半音階フォールバックは出ない)
    #[test]
    fn build_pitched_clip_after_instrument_falls_back_to_registry_scale() {
        use crate::ast::scale::ScaleDef;
        use crate::ast::Block;

        let ctx = CompletionContext::PitchedClipAfterInstrument { scale: None };
        let mut registry = Registry::new();
        registry.register_block(Block::Scale(ScaleDef {
            root: NoteName::A,
            scale_type: ScaleType::Minor,
        }));
        let items = build_completion_items(&ctx, &registry);

        // a minor 構成音: a b c d e f g
        let scale_notes: Vec<&str> = items
            .iter()
            .filter(|i| i.sort_text.as_deref().is_some_and(|s| s.starts_with("0_")))
            .map(|i| i.label.as_str())
            .collect();
        assert_eq!(scale_notes, vec!["a", "b", "c", "d", "e", "f", "g"]);

        // 半音階フォールバック (sortText "2_*") は出さない
        let chromatic_count = items
            .iter()
            .filter(|i| i.sort_text.as_deref().is_some_and(|s| s.starts_with("2_")))
            .count();
        assert_eq!(chromatic_count, 0);
    }

    /// scale が両方無い場合は半音階 17 音 (`2_`) と根音 × 全種類のコード名 (`3_`) を出す。
    /// 構成音 (`0_`)・ダイアトニック (`1_`) は出ない。
    /// Without any scale: chromatic 17 notes (`2_`) + all chord names (`3_`);
    /// no scale notes (`0_`) or diatonic chords (`1_`).
    #[test]
    fn build_pitched_clip_after_instrument_without_any_scale_uses_chromatic_and_all_chords() {
        let ctx = CompletionContext::PitchedClipAfterInstrument { scale: None };
        let registry = Registry::new();
        let items = build_completion_items(&ctx, &registry);

        // "0_*" / "1_*" sortText は無い
        assert!(items.iter().all(|i| i
            .sort_text
            .as_deref()
            .map(|s| !s.starts_with("0_") && !s.starts_with("1_"))
            .unwrap_or(true)));

        // NoteName が17件揃う (sort_text "2_*")
        let chromatic: Vec<&str> = items
            .iter()
            .filter(|i| i.kind == CompletionKind::NoteName)
            .map(|i| i.label.as_str())
            .collect();
        assert_eq!(chromatic.len(), 17);
        for item in items.iter().filter(|i| i.kind == CompletionKind::NoteName) {
            assert!(item
                .sort_text
                .as_deref()
                .is_some_and(|s| s.starts_with("2_")));
        }

        // ChordName が 17 × 24 件 (sort_text "3_*")
        let chords: Vec<&CompletionItem> = items
            .iter()
            .filter(|i| i.kind == CompletionKind::ChordName)
            .collect();
        assert_eq!(chords.len(), 17 * 24);
        assert!(chords
            .iter()
            .all(|i| i.sort_text.as_deref().is_some_and(|s| s.starts_with("3_"))));
    }

    /// clip-local scale は registry の top-level scale を上書きする。
    #[test]
    fn build_pitched_clip_after_instrument_clip_local_scale_overrides_registry() {
        use crate::ast::scale::ScaleDef;
        use crate::ast::Block;

        let ctx = CompletionContext::PitchedClipAfterInstrument {
            scale: Some((NoteName::C, ScaleType::Major)),
        };
        let mut registry = Registry::new();
        registry.register_block(Block::Scale(ScaleDef {
            root: NoteName::C,
            scale_type: ScaleType::Minor,
        }));
        let items = build_completion_items(&ctx, &registry);

        // clip-local の c major が反映されている (eb ではなく e が出る)
        let scale_notes: Vec<&str> = items
            .iter()
            .filter(|i| i.sort_text.as_deref().is_some_and(|s| s.starts_with("0_")))
            .map(|i| i.label.as_str())
            .collect();
        assert_eq!(scale_notes, vec!["c", "d", "e", "f", "g", "a", "b"]);
    }

    #[test]
    fn build_completion_items_for_device_after_port_returns_midi_ports_or_empty() {
        // CI 環境では ALSA が見えず list_ports() が Err になることがあるため、
        // 結果は「Vec<CompletionItem> として正しく返る」までを検証する。
        // 環境に依存して空 or 非空のどちらも許容する。
        //
        // In CI environments without ALSA, `list_ports()` may fail; we only
        // verify that the result is a well-formed `Vec<CompletionItem>`, and
        // tolerate both empty and non-empty results depending on the host.
        let ctx = CompletionContext::DeviceAfterPort;
        let registry = Registry::new();
        let items = build_completion_items(&ctx, &registry);

        // 全アイテムが Identifier kind かつ detail が "MIDI port" であること
        // Every returned item must be an Identifier whose detail is "MIDI port".
        for item in &items {
            assert_eq!(item.kind, CompletionKind::Identifier);
            assert_eq!(item.detail.as_deref(), Some("MIDI port"));
        }
    }
}
