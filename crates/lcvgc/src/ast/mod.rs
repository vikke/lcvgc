/// ASTモジュール: DSLの抽象構文木を定義する
/// AST module: defines the abstract syntax tree for the DSL
pub mod clip;
pub mod clip_arpeggio;
pub mod clip_articulation;
pub mod clip_bar_jump;
pub mod clip_cc;
pub mod clip_drum;
pub mod clip_note;
pub mod clip_options;
pub mod clip_repetition;
pub mod common;
pub mod device;
pub mod doc;
pub mod include;
pub mod instrument;
/// DSL キーワードの定義基盤（`keyword_enum!` と予約語の一覧）
/// Foundation of the DSL keyword definitions (`keyword_enum!` and the reserved words)
pub mod keyword;
pub mod kit;
pub mod playback;
pub mod scale;
pub mod scene;
pub mod session;
pub mod tempo;
pub mod unresolved;
pub mod var;

use clip::ClipDef;
use device::DeviceDef;
use include::IncludeDef;
use instrument::InstrumentDef;
use keyword::keyword_enum;
use kit::KitDef;
use playback::{MuteCommand, PauseCommand, PlayCommand, ResumeCommand, StopCommand, UnmuteCommand};
use scale::ScaleDef;
use scene::SceneDef;
use session::SessionDef;
use tempo::Tempo;
use var::VarDef;

keyword_enum! {
    /// トップレベルでブロックやコマンドを始めるキーワード（補完の表示順）
    /// Keywords starting a top-level block or command, in completion order
    pub enum TopLevelKeyword {
        /// デバイス定義
        /// Device definition
        Device => "device", reserved: true, "デバイス定義";
        /// 楽器定義
        /// Instrument definition
        Instrument => "instrument", reserved: true, "楽器定義";
        /// キット定義
        /// Kit definition
        Kit => "kit", reserved: true, "キット定義";
        /// クリップ定義
        /// Clip definition
        Clip => "clip", reserved: true, "クリップ定義";
        /// シーン定義
        /// Scene definition
        Scene => "scene", reserved: true, "シーン定義";
        /// セッション定義
        /// Session definition
        Session => "session", reserved: true, "セッション定義";
        /// テンポ設定
        /// Tempo setting
        Tempo => "tempo", reserved: true, "テンポ設定";
        /// スケール設定
        /// Scale setting
        Scale => "scale", reserved: true, "スケール設定";
        /// 変数定義
        /// Variable definition
        Var => "var", reserved: true, "変数定義";
        /// ファイルの取り込み
        /// File inclusion
        Include => "include", reserved: true, "ファイルの取り込み";
        /// シーン・セッションの再生
        /// Plays a scene or session
        Play => "play", reserved: true, "シーン・セッションの再生";
        /// 停止
        /// Stops playback
        Stop => "stop", reserved: true, "停止";
        /// 一時停止
        /// Pauses playback
        Pause => "pause", reserved: true, "一時停止";
        /// 一時停止からの再開
        /// Resumes paused playback
        Resume => "resume", reserved: true, "一時停止からの再開";
        /// クリップのミュート
        /// Mutes a clip
        Mute => "mute", reserved: true, "クリップのミュート";
        /// クリップのミュート解除
        /// Unmutes a clip
        Unmute => "unmute", reserved: true, "クリップのミュート解除";
    }
}

/// DSLのトップレベルブロック
/// A top-level block in the DSL.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// デバイス定義ブロック
    /// Device definition block
    Device(DeviceDef),
    /// インストゥルメント定義ブロック
    /// Instrument definition block
    Instrument(InstrumentDef),
    /// キット定義ブロック
    /// Kit definition block
    Kit(KitDef),
    /// クリップ定義ブロック
    /// Clip definition block
    Clip(ClipDef),
    /// シーン定義ブロック
    /// Scene definition block
    Scene(SceneDef),
    /// セッション定義ブロック
    /// Session definition block
    Session(SessionDef),
    /// テンポ設定ブロック
    /// Tempo setting block
    Tempo(Tempo),
    /// スケール定義ブロック
    /// Scale definition block
    Scale(ScaleDef),
    /// 変数定義ブロック
    /// Variable definition block
    Var(VarDef),
    /// インクルード定義ブロック
    /// Include definition block
    Include(IncludeDef),
    /// 再生コマンドブロック
    /// Play command block
    Play(PlayCommand),
    /// 停止コマンドブロック
    /// Stop command block
    Stop(StopCommand),
    /// ポーズコマンドブロック（§10.4）
    /// Pause command block (§10.4)
    Pause(PauseCommand),
    /// 再開コマンドブロック（§10.4）
    /// Resume command block (§10.4)
    Resume(ResumeCommand),
    /// クリップ・ミュートコマンドブロック（§10.4）
    /// Clip mute command block (§10.4)
    Mute(MuteCommand),
    /// クリップ・アンミュートコマンドブロック（§10.4）
    /// Clip unmute command block (§10.4)
    Unmute(UnmuteCommand),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::keyword::assert_keywords;

    /// 綴りと順序、綴りからの逆引きを確かめる。
    /// Checks the spellings, their order, and the reverse lookup.
    #[test]
    fn top_level_keyword_spellings() {
        assert_keywords::<TopLevelKeyword>(&[
            "device",
            "instrument",
            "kit",
            "clip",
            "scene",
            "session",
            "tempo",
            "scale",
            "var",
            "include",
            "play",
            "stop",
            "pause",
            "resume",
            "mute",
            "unmute",
        ]);
    }
}
