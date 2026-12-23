use crate::ast::keyword::keyword_enum;

keyword_enum! {
    /// device 本体のキーワード（補完の表示順）
    /// Keywords in a device body, in completion order
    pub enum DeviceKeyword {
        /// 出力先の MIDI ポート名
        /// MIDI port name to output to
        Port => "port", reserved: true, "MIDIポート名";
        /// MIDI Start/Stop を送出するか
        /// Whether to send MIDI Start/Stop
        Transport => "transport",
            reserved: true,
            "MIDI System Real-Time (Start/Stop) 送出の有効化 (true|false, 既定: true)";
    }
}

/// MIDIデバイス定義
/// MIDI device definition
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceDef {
    /// デバイス名
    /// Device name
    pub name: String,
    /// MIDIポート名
    /// MIDI port name
    pub port: String,
    /// MIDI System Real-Time (Start/Stop/Continue) をこの device に送出するか。
    /// DSL で省略された場合は `true`（既定値）。
    /// Whether to emit MIDI System Real-Time messages (Start/Stop/Continue)
    /// to this device. Defaults to `true` when omitted in the DSL.
    pub transport: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::keyword::assert_keywords;

    /// 綴りと順序、綴りからの逆引きを確かめる。
    /// Checks the spellings, their order, and the reverse lookup.
    #[test]
    fn device_keyword_spellings() {
        assert_keywords::<DeviceKeyword>(&["port", "transport"]);
    }
}
