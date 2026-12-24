# lcvgc (Live CV Gate Coder) DSL仕様


<!-- vim-markdown-toc GFM -->

* [概要](#概要)
* [起動オプション](#起動オプション)
* [1. デバイス定義 (device)](#1-デバイス定義-device)
    * [1.1 利用可能なMIDIポートの確認 (list_ports)](#11-利用可能なmidiポートの確認-list_ports)
    * [1.2 複数 device への振り分けルーティング](#12-複数-device-への振り分けルーティング)
* [2. 楽器定義 (instrument)](#2-楽器定義-instrument)
    * [Gate比率のデフォルト値](#gate比率のデフォルト値)
    * [velocityのデフォルト値](#velocityのデフォルト値)
* [3. キット定義 (kit)](#3-キット定義-kit)
* [4. テンポ (tempo)](#4-テンポ-tempo)
* [4.1 スケール (scale)](#41-スケール-scale)
* [5. ファイル分割 (include)](#5-ファイル分割-include)
* [6. 変数 (var)](#6-変数-var)
    * [6.1 スコープ](#61-スコープ)
    * [6.2 evalでの再定義](#62-evalでの再定義)
    * [6.3 includeとの関係](#63-includeとの関係)
    * [6.4 予約語](#64-予約語)
* [7. クリップ定義 (clip)](#7-クリップ定義-clip)
    * [7.1 barsオプション](#71-barsオプション)
    * [7.2 拍子 (time)](#72-拍子-time)
    * [7.3 スケール指定 (scale)](#73-スケール指定-scale)
    * [7.4 オクターブシフト (`[>>]` / `[<<]`)](#74-オクターブシフト---)
    * [7.5 音程楽器の記法](#75-音程楽器の記法)
        * [パースルール](#パースルール)
    * [7.6 省略記法](#76-省略記法)
        * [単音の省略](#単音の省略)
        * [コード名の省略](#コード名の省略)
        * [単音とコード名の混在](#単音とコード名の混在)
        * [和音内の省略](#和音内の省略)
    * [7.7 繰り返し](#77-繰り返し)
    * [7.8 アーティキュレーション（Gate制御）](#78-アーティキュレーションgate制御)
        * [通常（ノーマル）](#通常ノーマル)
        * [スタッカート `'`](#スタッカート-)
        * [Gate比率の直接指定 `gN`](#gate比率の直接指定-gn)
        * [組み合わせ](#組み合わせ)
        * [記法まとめ](#記法まとめ)
        * [Gate長の計算](#gate長の計算)
        * [リトリガーの保証](#リトリガーの保証)
        * [最小Gate Off期間](#最小gate-off期間)
    * [7.9 複数行記述](#79-複数行記述)
    * [7.10 小節ジャンプ (`>N`)](#710-小節ジャンプ-n)
    * [7.11 `|` 拍境界スナップ（音程楽器）](#711--拍境界スナップ音程楽器)
    * [7.12 和音（角括弧記法）](#712-和音角括弧記法)
    * [7.13 コード名記法](#713-コード名記法)
    * [7.14 アルペジオ](#714-アルペジオ)
    * [7.15 ドラム（ステップシーケンサー記法）](#715-ドラムステップシーケンサー記法)
        * [ヒット記号](#ヒット記号)
        * [`|` 拍境界スナップ](#-拍境界スナップ)
        * [`>N` 小節ジャンプ](#n-小節ジャンプ)
        * [繰り返し](#繰り返し)
        * [確率行](#確率行)
    * [7.16 CCオートメーション](#716-ccオートメーション)
        * [ステップ方式](#ステップ方式)
        * [時間指定方式](#時間指定方式)
        * [指数カーブ補間](#指数カーブ補間)
        * [両方式の混在](#両方式の混在)
* [8. シーン定義 (scene)](#8-シーン定義-scene)
    * [8.1 確率](#81-確率)
    * [8.2 シャッフル](#82-シャッフル)
    * [8.3 重み付きシャッフル](#83-重み付きシャッフル)
    * [8.4 テンポ変化](#84-テンポ変化)
    * [8.5 組み合わせ](#85-組み合わせ)
* [9. セッション定義 (session)](#9-セッション定義-session)
* [10. 再生制御](#10-再生制御)
    * [10.1 シーン再生](#101-シーン再生)
    * [10.2 セッション再生](#102-セッション再生)
    * [10.3 停止](#103-停止)
    * [10.3.1 一時停止と再開 (pause / resume)](#1031-一時停止と再開pause--resume)
    * [10.3.2 クリップのミュートと解除 (mute / unmute)](#1032-クリップのミュートと解除mute--unmute)
    * [10.4 再生制御の semantics (stop / pause / mute)](#104-再生制御の-semanticsstop--pause--mute)
    * [10.5 MIDI トランスポートメッセージの送出 (Start / Stop)](#105-midi-トランスポートメッセージの送出start--stop)
* [11. エラーハンドリング](#11-エラーハンドリング)
    * [11.1 eval失敗](#111-eval失敗)
    * [11.2 未定義の参照](#112-未定義の参照)
    * [11.3 削除操作](#113-削除操作)
    * [11.4 エンジン内部のパニック](#114-エンジン内部のパニック)
    * [11.5 MIDI出力エラー](#115-midi出力エラー)
    * [11.6 Neovim接続断](#116-neovim接続断)
* [12. 文法ルールまとめ](#12-文法ルールまとめ)

<!-- vim-markdown-toc -->

## 概要

lcvgcは、テキストベースのDSLでMIDIシーケンスを記述し、リアルタイムに評価・再生するライブコーディングエンジンである。エディタから任意のブロックを選択して評価（eval）することで、再生中の楽曲をリアルタイムに変更できる。

モジュラーシンセ（CV/Gate）からMIDIシンセ全般のシーケンスに対応する。

ファイル拡張子は `.cvg` を使用する。

本仕様の主な構文には、デーモンが生成する文法チュートリアル（`tutorial` リクエスト、[lsp-in-out.ja.md](lsp-in-out.ja.md) 第 4.13 節）がある。チュートリアルは各パーサが持つ構文ドキュメント（説明と例文）から組み立てられ、例文はすべてパーサで解析できることをテストで検証している。

---

## 起動オプション

```
lcvgc [OPTIONS]

OPTIONS:
  --file <path>          起動時に読み込むDSLファイル (.cvg)
  --port <N>             LSPサーバーのリッスンポート。デフォルト: 5555
  --midi-device <name>   MIDI出力デバイス名。省略でシステムデフォルト
  --log-level <level>    ログレベル (error, warn, info, debug)。デフォルト: info
  --config <path>        設定ファイルパス。デフォルト: ~/.config/lcvgc/config.toml
  --watch <path>         指定パスのファイル変更を監視し、変更時に自動で再評価する（ホットリロード）
  -V, --version          バージョン表示
  -h, --help             ヘルプ表示
```

**例:**

```bash
# デフォルト設定で起動
$ lcvgc

# ファイルを読み込んで起動
$ lcvgc --file my_song.cvg

# ポートとMIDIデバイスを指定
$ lcvgc --port 7777 --midi-device "IAC Driver Bus 1"

# デバッグログ付きで起動
$ lcvgc --file live.cvg --log-level debug
```

`--file` で指定したファイルは起動時に全ブロックが自動evalされる。Neovimから `:LcvgcEval` せずに初期状態をセットアップしたい場合に便利。

---

## 1. デバイス定義 (device)

MIDIポートに名前を付ける。ポート名はOS上でMIDIデバイスとして認識されている名前を引用符なしで指定する。`port` の値は改行または `}` の手前までがポート名として扱われる。

```
device mutant_brain {
  port Mutant Brain
}

device volca_keys {
  port volca keys
}
```

`device` ブロック内では以下のオプションを指定できる:

| キー | 型 | 既定値 | 説明 |
|------|-----|--------|------|
| `port` | 文字列（引用符なし、行末/`}`まで） | （必須） | OS 上の MIDI 出力ポート名 |
| `transport` | `true` または `false` | `true` | `play` / `stop` 実行時に MIDI System Real-Time (Start/Stop) をこの device に送出するかどうか (§10.5 参照) |

`port` と `transport` は順序自由で、それぞれ最大 1 回だけ指定できる。

`port` の値は行末または `}` までをそのまま取るため、`port` 行の末尾に `//` コメントを書くとコメントまでポート名に含まれる。コメントは別の行に書くこと。

```
device mb {
  port Mutant Brain
  transport true        // 既定値なので省略可
}

device monitor_synth {
  port USB MIDI
  transport false       // この device には Start/Stop を送らない
}
```

### 1.1 利用可能なMIDIポートの確認 (list_ports)

`device` の `port` に指定するポート名は、OS上でMIDIデバイスとして認識されている名前と一致している必要がある。利用可能なMIDIポートの一覧は、エンジンのJSONプロトコルで `list_ports` コマンドを送信して取得できる。

**リクエスト:**

```json
{"type": "list_ports"}
```

**レスポンス:**

```json
{
  "success": true,
  "ports": [
    {"name": "Mutant Brain:Mutant Brain MIDI 1 28:0", "direction": "out"},
    {"name": "volca keys:volca keys MIDI 1 24:0", "direction": "out"},
    {"name": "Mutant Brain:Mutant Brain MIDI 1 28:0", "direction": "in"},
    {"name": "nanoKONTROL2:nanoKONTROL2 MIDI 1 32:0", "direction": "in"}
  ]
}
```

| フィールド | 型 | 説明 |
|-----------|------|------|
| `name` | string | OS上のMIDIポート名。`device` の `port` にそのまま指定できる |
| `direction` | string | `"out"` = MIDI出力ポート、`"in"` = MIDI入力ポート |

Neovimプラグインは `device` ブロック内の `port` 補完時にエンジンへ `list_ports` を送信し、取得したポート名を補完候補として提示する。エンジンとエディタが別ホスト（例: エディタはWSL2、エンジンはWindows Native）で動作する構成でも、エンジン側の実際のMIDIポートが取得できる。`device` の `port` には `direction: "out"` のポート名を指定する。

### 1.2 複数 device への振り分けルーティング

`instrument.device` および `kit.device` で指定された device 論理名は、MIDI 送出時の「送出先 sink」のキーとして使われる。起動時エンジンは DSL 中の全 `device` ブロックを読み取り、`device name -> MIDI 出力ポート接続` のマップ（`PortManager` + `MidirSink`）を構築する。

再生時は clip から生成された各 MIDI イベントに、その clip が参照する `instrument.device`（または `kit.device`）が**コンパイル時に**埋め込まれ、`PlaybackDriver` はこの値をキーに対応する sink へ振り分ける。

#### ルーティング規約

- **1 clip = 1 device**: 1 つの clip の全イベントは、その clip が参照する instrument（または kit）の device に集約される。clip 内に複数 instrument を並べた場合でも、各 instrument の `device` によって行ごとに振り分け先が決まる。
- **`AllNotesOff` も device 別**: `stop`/`mute`/`pause` 等で発行される `CC#123 value=0` は、`(device 論理名, channel 番号)` のペアで蓄積され、該当 device の sink にのみ送出される。他 device には届かない。
- **未登録 device へのイベント**: 起動時に接続に失敗した device、あるいは sink マップに存在しない device 名を持つイベントは warn ログに記録され、ドロップされる（エンジンは停止しない）。
- **接続失敗の部分成功**: ある device の MIDI ポート接続が失敗しても、他 device への再生は継続する。
- **後方互換の `default` sink**: CLI オプション `--midi-device <ポート名>` で指定された接続は、論理名 `"default"` として sink マップに追加される。コンパイル時に device 未指定だった古い clip 経路 (MidiEvent.device が空文字列) は `"default"` にフォールバックする。

#### 起動時の sink マップ構築

1. 設定ロード後、Evaluator の Registry から `DeviceDef` 一覧を取得する
2. 各 `DeviceDef.name` を論理名として `PortManager::connect(name, port)` を実行
3. 成功した device は `MidirSink::new(pm, name)` として sink マップに登録
4. 失敗した device は warn ログを出して skip（他 device は継続）
5. `--midi-device` 指定があれば `"default"` として追加接続を試みる
6. sink マップが空でなければ `run_driver(evaluator, sinks, clock)` を tokio::spawn で起動

---

## 2. 楽器定義 (instrument)

device + MIDIチャンネルの組み合わせに名前を付ける。ドラム系は固定ノートを指定する。Gate比率でNote On〜Note Offの期間を制御する。CCマッピングでコントロールチェンジにエイリアスを付けられる。

```
instrument bass {
  device mutant_brain
  channel 1
  gate_normal 80           // 通常のGate比率 (%)。省略時: 80
  gate_staccato 40         // スタッカート時のGate比率 (%)。省略時: 40
  velocity_normal 100      // 通常velocity (0-127)。`vN` 未指定ノートの既定値。省略時: 100
  velocity_accent 127      // アクセントvelocity (0-127)。ドラムの `X` の既定値。省略時: 127
  velocity_ghost 40        // ゴーストvelocity (0-127)。ドラムの `o` の既定値。省略時: 40
  cc cutoff 74             // CC#74 に "cutoff" というエイリアスを付ける
  cc resonance 71          // CC#71
}

instrument lead {
  device mutant_brain
  channel 2
  gate_normal 75
  gate_staccato 30
  cc cutoff 74
  cc vibrato 1
}

instrument pad {
  device mutant_brain
  channel 3
  gate_normal 100          // 100 = レガート（Gate Offなし）
  gate_staccato 60
  cc pan 10
}

instrument keys {
  device mutant_brain
  channel 3
}
// gate_normal, gate_staccato 省略 → デフォルト値が適用される

// ドラム系: 固定ノートを持つ
instrument bd {
  device mutant_brain
  channel 10
  note c2
  gate_normal 50           // ドラムでもGate制御可能
  gate_staccato 20
}

// モジュラーシンセのアルゴリズム切り替え等
instrument mod_osc {
  device mutant_brain
  channel 4
  cc algorithm 12          // モジュール固有のCC番号
  cc waveform 14
}
```

### Gate比率のデフォルト値

| パラメータ | デフォルト値 |
|-----------|-------------|
| `gate_normal` | 80 |
| `gate_staccato` | 40 |

### velocityのデフォルト値

`velocity_normal` / `velocity_accent` / `velocity_ghost` で velocity の既定値を上書きできる（いずれも省略可、変数参照も可）。

| パラメータ | デフォルト値 | 適用範囲 |
|-----------|-------------|---------|
| `velocity_normal` | 100 | 音程楽器: `vN` 未指定ノートの既定velocity。ドラム: `x`（通常ヒット）の既定velocity |
| `velocity_accent` | 127 | ドラム: `X`（アクセントヒット）の既定velocity |
| `velocity_ghost` | 40 | ドラム: `o`（ゴーストヒット）の既定velocity |

- 音程楽器ではノートに `vN`（例: `c4v80`）を付けると `velocity_normal` より優先される。
- `velocity_accent` / `velocity_ghost` は主にドラム（kit）の `X` / `o` ヒットの既定velocityを上書きするためのもの。音程楽器のノート記法には accent / ghost を表す記号がないため、音程楽器では直接使われない。

---

## 3. キット定義 (kit)

ドラム系楽器をまとめて定義する。deviceはキットレベルで指定する。各楽器に `gate_normal`, `gate_staccato`, `velocity_normal`, `velocity_accent`, `velocity_ghost` を指定可能（省略時はデフォルト値）。`velocity_normal` / `velocity_accent` / `velocity_ghost` はそれぞれ `x` / `X` / `o` ヒットの既定velocityを上書きする。

```
kit tr808 {
  device mutant_brain
  bd    { channel 10, note c2, gate_normal 50, gate_staccato 20 }
  snare { channel 10, note d2, velocity_accent 120, velocity_ghost 30 }
  hh    { channel 10, note f#2, gate_normal 30, gate_staccato 10 }
  oh    { channel 10, note a#2, gate_normal 80 }
  clap  { channel 10, note d#2 }
}
```

---

## 4. テンポ (tempo)

グローバルに設定する。独立してeval可能。

```
// リテラル値で設定
tempo 120

// 即座に変更（evalするだけ）
tempo 140
```

scene内でテンポの変化を指定できる。

```
// ループごとに+5bpm
scene buildup {
  drums_a
  bass_a
  tempo +5
}

// リテラル値で固定に戻す
scene drop {
  drums_a
  bass_a
  tempo 120
}
```

scene 内 `tempo` 行は **scene が 1 ループ完了するたびに** 評価され clock に適用される。`tempo +5` は累積、`tempo 120` は毎ループ 120 に再セット（冪等）。scene を `play` した直後 1 ループ目には適用されず、最初のループ完了境界で初めて反映される。session で別 scene へ遷移する境界も「直前 scene のループ完了」として直前 scene の tempo 行が適用される。

`tempo +N` / `tempo -N` の符号と数値の間には**行内空白（スペース・タブ）を任意個数挟める**（改行は不可）。`tempo +5`, `tempo + 5`, `tempo +  \t  5` はすべて同義。

---

## 4.1 スケール (scale)

グローバルに設定する。独立してeval可能。clipの `[scale ...]` で上書きできる。スケール指定は再生動作には影響せず、LSP補完のためのヒント情報。

書式は `scale <ルート音>_<スケールタイプ>`。ルート音とスケールタイプを `_` でつないだ 1 語で書く（空白区切りの `scale c minor` は構文エラー）。ルート音のシャープは `c#` と `cs` のどちらでも書ける（セクション7.5参照）。

```
// グローバルに設定
scale c_minor

// 即座に変更（evalするだけ）
scale d_dorian

// シャープのルート音（2行とも同じ意味）
scale cs_minor
scale c#_minor
```

clipレベルで上書きする場合:

```
scale c_minor

clip bass_a [bars 1] {
  // グローバルのscale (c_minor) が適用される
  bass c:3:8 eb f::4 g::2
}

clip lead_a [bars 1] [scale d_dorian] {
  // clipレベルで上書き → d_dorian が適用される
  lead d:3:4 e f g
}
```

clipに `[scale ...]` が指定されていない場合、グローバルのscaleが適用される。グローバルのscaleも未設定の場合、LSPは音名とコード名（根音 × 全種類）の一般的な補完のみ行う。

---

## 5. ファイル分割 (include)

相対パスで別の `.cvg` ファイルを読み込む。**includeはファイル先頭にのみ記述可能**（C言語の`#include`と同様）。非includeブロックの後にincludeを記述するとエラーとなる。循環includeはパースエラーになる。同じファイルを2回以上includeした場合、2回目以降はサイレントにスキップされる（エンジンが読み込み済みパスを管理する）。

```
include ./setup.cvg
include ./clips/drums.cvg
include ./clips/bass.cvg
```

```
// setup.cvg
var dev = mutant_brain

// drums.cvg
include ./setup.cvg       // 1回目: 読み込む

// song.cvg
include ./setup.cvg       // 読み込む
include ./drums.cvg       // drums.cvg内のinclude setup.cvg はスキップ
```

ファイルパスの補完は、エディタのプラグイン（lcvgc.nvim）が提供する。エンジンはエディタと別の環境で動くことがあるため、パスの候補を返さない。

---

## 6. 変数 (var)

`var 名前 = 値` で変数を定義する。参照は `$` なしで名前をそのまま書く。パーサーは値の位置にある識別子をまずスコープ内の変数として探し、見つかれば展開、見つからなければリテラルとして扱う。

```
// グローバル変数
var dev = mutant_brain
var default_gate = 80
var bass_ch = 1
var cutoff_cc = 74

instrument bass {
  device dev                    // 変数dev → mutant_brain
  channel bass_ch               // 変数bass_ch → 1
  gate_normal default_gate      // 変数default_gate → 80
  cc cutoff cutoff_cc           // 変数cutoff_cc → 74
}

instrument lead {
  device mutant_brain           // 変数を通さず直接書いてもok
  channel 2
}
```

### 6.1 スコープ

グローバル（トップレベル）とブロック（`{}` 内）の2段スコープ。内側が優先（シャドーイング）。

```
var ch = 1

instrument bass {
  var ch = 3                    // ブロック内で別の値
  device mutant_brain
  channel ch                    // → 3
}

instrument lead {
  device mutant_brain
  channel ch                    // → 1（グローバル）
}
```

### 6.2 evalでの再定義

グローバル変数を再evalすれば値が変わる。ただし、既にevalされたブロックには影響しない（次にそのブロックをevalした時に反映される）。

```
var dev = mutant_brain
// bassをeval → mutant_brainを使用

var dev = keystep
// bassを再eval → keystepを使用
```

### 6.3 includeとの関係

includeしたファイルのグローバル変数は呼び出し元にマージされる。名前が衝突した場合は後からevalされた方が勝つ。

```
// config.cvg
var dev = mutant_brain
var default_gate = 80
```

```
// song.cvg
include ./config.cvg          // dev, default_gate が使える
var default_gate = 90           // 上書き

instrument bass {
  device dev                    // → mutant_brain
  channel 1
  gate_normal default_gate      // → 90（上書き後の値）
}
```

### 6.4 予約語

以下のキーワードは変数名に使えない:

`device`, `instrument`, `kit`, `clip`, `scene`, `session`, `include`, `tempo`, `play`, `stop`, `pause`, `resume`, `mute`, `unmute`, `var`, `port`, `transport`, `channel`, `note`, `gate_normal`, `gate_staccato`, `velocity_normal`, `velocity_accent`, `velocity_ghost`, `cc`, `use`, `resolution`, `arp`, `bars`, `time`, `scale`, `repeat`, `loop`

---

## 7. クリップ定義 (clip)

再生パターンの単位。evalで同名のclipを再送信すると上書きされ、再生中のsceneが使用しているclipはtransport起点から数えた**4小節グリッドの頭**で新しい内容に切り替わる（差し替え待ちの全clipが同じグリッド頭で一斉にcommitされる）。これにより長いclipでも切替までの待ちは最大4小節に収まる。新clipはその小節頭（自分のtick 0）から鳴り始める。現状は4/4専用の固定値で、変拍子対応は将来課題。

この**4小節グリッド**は、楽譜上の小節位置ではなく **transport起点（曲頭 = play 開始）から実際に演奏した小節数**で数える（累積 tick `transport_tick` を `4 × 1小節tick` で割った境界）。scene の遷移や session の `[loop]` エントリの繰り返しでリセットされず、曲頭から一貫して4小節ごとに刻まれる。session 再生中に scene が切り替わっても同じグリッド上に乗る。

### 7.1 barsオプション

```
// bars指定: N小節に合わせる
// 足りなければ末尾を休符で埋める
// あふれたらN小節分の長さで切り捨て（ワーニング表示、エラーにはならない）
clip bass_a [bars 1] {
  bass c:3:8 c:3:8 eb:3:8 f:3:4 g:3:2
}

// bars省略: clip内の音符の合計長でループする
// 異なる長さのclipを同時に鳴らすとポリリズムになる
clip bass_poly {
  bass c:3:4 eb:3:4 f:3:4
}
```

### 7.2 拍子 (time)

clipごとに拍子を指定できる。省略は4/4。

```
// 3/4拍子
clip waltz_bass [bars 2] [time 3/4] {
  bass c:3:4 e g
  bass f:3:4 a c
}

// 4/4（デフォルト、省略可）
clip drums_a [bars 1] {
  use tr808
  resolution 16
  // 16ステップ = 4拍
  bd x|x|x|x
}

// 3/4のドラム
clip drums_waltz [bars 1] [time 3/4] {
  use tr808
  resolution 16
  // 12ステップ = 3拍
  bd x|x|x
}
```

### 7.3 スケール指定 (scale)

clipにスケールを指定すると、LSPがそのスケールのダイアトニックコードと進行候補を補完に出す。スケール指定は再生動作には影響せず、LSP補完のためのヒント情報。

```
// スケール指定
clip chords_a [bars 4] [scale c_minor] {
  keys cm7:4:2       // LSPが次のコード候補を出す:
                     //   fm7 (IVm7), gm7 (Vm7), g7 (V7),
                     //   ebM7 (bIII), abM7 (bVI), bb7 (bVII), dm7b5 (IIm7b5)
  keys fm7:3:2
  keys g7:3:2
  keys cm7:4:1
}

// メジャースケール
clip chords_b [bars 4] [scale g_major] {
  keys gM7:4:2       // I → 候補: am7(II), bm7(III), cM7(IV), d7(V), em7(VI)
  keys cM7:4:2
  keys d7:3:2
  keys gM7:4:1
}

// モードも指定可能
clip chords_c [bars 4] [scale d_dorian] {
  keys dm7:4:2
  keys g7:3:2
  keys em7:3:2
  keys dm7:4:1
}
```

LSP補完の動作:

- `scale ` / `[scale ` の後 → ルート音 17 種 × スケールタイプ 9 種の全組み合わせ: `c_major`, `c_minor`, ... `cs_major`, ... `b_locrian`
  - ルート音を打つと候補がそのルート音のものに絞り込まれる（例: `cs` → `cs_major`, `cs_minor`, ...）
  - シャープは `cs` 形式で出す（`c#` 形式は候補に出さない）。エディタの単語区切りに `#` が含まれなくても絞り込みが効くようにするため
- clip 内の楽器名の後ろ（音名・コードを書く位置）→ 次の順に並ぶ
  1. scale 解決時: そのスケールの構成音 7 音
  2. scale 解決時: そのスケールのダイアトニックコード 7 つ（メジャーは `cM` のように `M` を付ける。付けないと単音になるため）
  3. scale 未解決時: 単音 17 種（`c`, `cs`, `db`, ...）
  4. 常に: 根音 17 種 × コードサフィックスの全表記（別名を含む 24 表記）= 408 件（例: `csus4`, `cdim`, `cadd9`, `csm7`, `cMaj7`）。ダイアトニックと同じものは重複させない
  - シャープは `cs` 形式で出す。`cs` まで打つと C# 系のコード（`csm7`, `csM7`, ...）と `csus2` / `csus4`（C の sus）が残り、`css` まで打つと `cssus2` / `cssus4` だけが残る
  - `csus4` は C sus4、`cssus4` は C# sus4 と解釈される
- 直前のコードがある場合 → 進行テーブルに基づく次のコード候補（degree情報付き）

サポートするスケールタイプ:

| スケール | ダイアトニックコード例 (key=c) |
|----------|------|
| major | cM7, dm7, em7, fM7, g7, am7, bm7b5 |
| minor (natural) | cm7, dm7b5, ebM7, fm7, gm7, abM7, bb7 |
| harmonic_minor | cmM7, dm7b5, ebM7#5, fm7, g7, abM7, bdim7 |
| melodic_minor | cmM7, dm7, ebM7#5, f7, g7, am7b5, bm7b5 |
| dorian | cm7, dm7, ebM7, f7, gm7, am7b5, bbM7 |
| mixolydian | c7, dm7, em7b5, fM7, gm7, am7, bbM7 |

clipの `[scale ...]` は省略可能。省略した場合、グローバルの `scale` 設定（セクション4.1参照）が適用される。グローバルも未設定の場合、LSPは音名とコード名の一般的な補完のみ行う。

### 7.4 オクターブシフト (`[>>]` / `[<<]`)

clip 定義のオプション位置に `[>>]` / `[<<]` を書くと、その clip 全体のピッチを 1 オクターブ（12 半音）単位で上下にシフトできる。

```
// clip 全体を +1 オクターブ
clip lead_up [>>] {
  lead c:4:4 e g    // 実際の発音は C5, E5, G5
}

// clip 全体を -1 オクターブ
clip bass_down [<<] {
  bass c:3:4 e g    // 実際の発音は C2, E2, G2
}

// [>>] / [<<] を複数並べると合算される
clip lead_up2 [>> >>] {  // +2 オクターブ
  lead c:4:4
}

clip net_up [>> >> <<] {  // +1 オクターブ（合算結果）
  lead c:4:4
}
```

仕様:

- `[>>]` … +1 オクターブ、`[<<]` … -1 オクターブ。
- 括弧内に `>>` / `<<` を空白区切りで複数並べると **合算** される（`[>> >>]` で +2、`[>> <<]` で ±0）。
- `[>>] [>>]` のように括弧を分けて複数指定した場合も合算される。
- LSP は `[` の後の補完に `>>` / `<<` を出す。重ねて書けるため、`bars` などと違い、使用済みでも候補に残る。
- `[bars ...]` / `[time ...]` / `[scale ...]` と任意の順序で併記できる。
- シフトの対象は **音程楽器（pitched）の clip のみ**。ドラム clip では効果を持たない。
- シフト後の MIDI ノート番号が範囲 (0-127) を外れる場合は **コンパイルエラー** となる。
- シフトは clip 内の明示オクターブ指定（`c:3` など）にも省略時の引き継ぎオクターブにも一律で効く。

### 7.5 音程楽器の記法

書式: `楽器名 音名orコード名[:オクターブ][:音長] ...`

単音・コード名ともに `:` 区切りの3セクション形式で統一する。

```
clip bass_a [bars 1] {
  // フル表記（3セクション）
  bass c:3:8 c:3:8 eb:3:8 f:3:4 g:3:2

  // 省略表記: オクターブと音長は直前の値を引き継ぐ
  // clip先頭のデフォルトは o4 :4
  bass c:3:8 c f::4 g::2
  //   c:3:8 → o3, :8がセットされる
  //   c     → o3, :8を引き継ぐ
  //   f::4  → o3を引き継ぎ、音長だけ:4に変更（::でオクターブ省略）
  //   g::2  → o3を引き継ぎ、音長だけ:2に変更
}

clip lead_a [bars 1] {
  lead eb:5:4 d::8 c bb:4:2
  //   eb:5:4 → o5, :4
  //   d::8   → o5引き継ぎ, :8に変更
  //   c      → o5, :8
  //   bb:4:2 → o4, :2
}
```

- 音名: `c c# db d d# eb e f f# gb g g# ab a a# bb b` (全て小文字)
  - シャープは `s` 形式でも書ける: `cs`=`c#`, `ds`=`d#`, `fs`=`f#`, `gs`=`g#`, `as`=`a#`（例: `cs:3:8`, `csm7`）
  - `csus4` のように幹音の直後に `sus` が続く場合は「幹音 + sus」（C sus4）と読む。C# の sus コードは `cssus4` / `c#sus4` と書く
- コード名: `cm7`, `fM7`, `g7` 等（サフィックス一覧はセクション7.13参照）
- オクターブ: `0-9` — `:` 区切りで指定。省略で直前を引き継ぐ
- 音長: `1`=全音符, `2`=半音符, `4`=四分, `8`=八分, `16`=十六分, 付点は`4.` `8.`のように`.`を付ける。省略で直前を引き継ぐ。1以上の整数で指定し、`0` は構文エラーになる
- 休符: `r[:音長]` (音長は省略で直前を引き継ぐ。`r:0` は構文エラー)
- スタッカート: `'` をノートの末尾に付ける → `gate_staccato` が適用される
- Gate直接指定: `gN` をノートの末尾に付ける → Gate比率N%で再生

#### パースルール

単音・コード名ともに共通のパースルール。

| 記法 | オクターブ | 音長 | 説明 |
|------|-----------|------|------|
| `c` / `cm7` | 引き継ぎ | 引き継ぎ | 両方省略 |
| `c:3` / `cm7:4` | 3 / 4 | 引き継ぎ | オクターブのみ指定 |
| `c:3:8` / `cm7:4:2` | 3 / 4 | 8分 / 2分 | フル表記 |
| `c::8` / `cm7::2` | 引き継ぎ | 8分 / 2分 | オクターブ省略、音長だけ変更 |

### 7.6 省略記法

オクターブと音長は直前の値を引き継ぐ。clip先頭のデフォルトは o4, :4。この引き継ぎは行をまたいでも維持される。

#### 単音の省略

```
clip bass_a [bars 2] {
  bass c:3:8 c f::4 g::2
  //   c:3:8 → o3, :8
  //   c     → o3, :8（両方引き継ぎ）
  //   f::4  → o3引き継ぎ, :4に変更（::でオクターブ省略）
  //   g::2  → o3引き継ぎ, :2に変更

  // 2行目も前行末の状態(o3, :2)を引き継ぐ
  bass ab::8 g eb::4 c::2
}
```

#### コード名の省略

コード名でもパースルールは同じ。`::` でオクターブ省略+音長変更も同じ。

```
clip chords_a [bars 4] {
  keys cm7:4:2       // o4, :2
  keys fm7::1        // o4引き継ぎ, :1に変更（::でオクターブ省略）
  keys g7            // o4, :1 両方引き継ぎ
  keys cm7:3:4       // o3に変更, :4に変更
}
```

#### 単音とコード名の混在

同じclip内で単音とコード名を書いた場合も、オクターブ・音長は一貫して引き継がれる。

```
clip mixed_a [bars 2] {
  keys cm7:4:2                   // o4, :2
  keys [f:3 a c eb]:2            // o3（明示）, :2
  keys bbM7::1                   // o3引き継ぎ, :1（::でオクターブ省略）
}
```

#### 和音内の省略

和音（角括弧記法）内では、最初の音のオクターブが基準になり以降省略可。

```
keys [c:4 eb g bb]:2         // c:4でo4確定、eb,g,bbはo4
keys [f:3 a c eb]:2          // f:3でo3、a,c,ebはo3
keys [bb:3 d:4 f a]:1        // オクターブまたぎは明示
```

### 7.7 繰り返し

`()*N` でフレーズを繰り返す。ドラムのステップシーケンサー記法と共通の記法。

```
clip bass_a [bars 4] {
  // フレーズ全体を4回繰り返す
  bass (c:3:8 c f::4 g::2)*4

  // 一部だけ繰り返し
  bass c:3:8 (c eb)*3 f::4 g::2
}

clip chords_a [bars 4] {
  // コード進行の繰り返し
  keys (cm7:4:2 fm7::1)*2
}
```

繰り返し内のオクターブ・音長の引き継ぎは、繰り返しの各回で先頭に戻らず、前回末尾の状態を引き継ぐ。

#### 空白とグルーピング

- `(`/`)`/`*`/数字の境界には **空白 (スペース・タブ・改行) を任意個数挟める**。以下はすべて同義:

```
(c d e f)*4
( c d e f )*4
(c d e f) * 4
(c d e f)*  4
(
    c d e f
    g a b c
) * 8
```

- `*N` を **省略した `( ... )` は単なるグルーピング括弧** として扱われ、中身がそのまま展開される。整形のために括弧でくくる用途や、`*N` の有無を後から切り替える編集に使える。

```
lead ( c d e f )    // ≡  lead c d e f
```

### 7.8 アーティキュレーション（Gate制御）

音符のGate長（Note On〜Note Offの期間）をアーティキュレーションで制御する。

#### 通常（ノーマル）

修飾なしのノートには、instrumentに設定された `gate_normal` が適用される。

```
clip bass_a [bars 1] {
  bass c:3:8 c f::4 g::2
  // → 各ノートの音長 × 80%（bassのgate_normal）がGate On期間
}
```

#### スタッカート `'`

ノートの末尾に `'` を付けると `gate_staccato` が適用される。

```
clip bass_stac [bars 1] {
  bass c:3:8' c' f::4' g::2
  // → 各ノートの音長 × 40%（bassのgate_staccato）がGate On期間
}
```

#### Gate比率の直接指定 `gN`

特定のノートだけGate比率を変更したい場合、`gN` で直接パーセンテージを指定する。

```
clip bass_mix [bars 1] {
  bass c:3:8 eg95 f::4 g::2
  // → eのみ95%、他はgate_normal(80%)
}
```

#### 組み合わせ

付点音符 + スタッカート、付点音符 + Gate直接指定も可能。

```
clip bass_combo [bars 1] {
  bass c:3:4.' d:8              // 付点四分 + スタッカート
  bass e:3:4.g30 f:8            // 付点四分 + Gate 30%
}
```

#### Velocity 直接指定 `vN`

ノートの末尾に `vN` を付けると、そのノートの Note On に対する MIDI velocity を上書きする。

- `N` の範囲は `0` – `127` (MIDI velocity 値域)。
- `vN` を省略した場合、コンパイラは Note On の velocity を `100` で出力する。
- `vN` は Note On のみに作用し、対応する Note Off の velocity は常に `0`。
- `vN` は gate 修飾子 (`'` / `gN`) や付点 (`.`) と独立で、これらと自由に組合せできる。

```
clip bass_velocity [bars 1] {
  bass c:3:4v127 d:4 e:4v40 f:4         // accent、通常、ghost、通常
  bass c:3:4.v90 d:4'v110 e:4g95v100    // 他の修飾子と組合せ可能
}
```

#### サフィックス修飾子の順序

- **付点 `.`** は音価の一部として扱い、音価フィールドの直後に置く (`c:3:4.`)。他の修飾子と順不同にはできない。
- アーティキュレーション / velocity 系修飾子 — `'`（スタッカート）/ `gN`（Gate比率直接）/ `vN`（Velocity 直接）— には以下が適用される。
  - **順序は不同**: `c:3:4g95v100` と `c:3:4v100g95` は同じノートとして解釈される。
  - **各修飾子は高々 1 回**まで指定可能。重複指定 (例: `c:3:4v100v90`、`c:3:4g30g50`) はパースエラー。
  - **`'` と `gN` は両立不可**。どちらも gate 比率を決めるため、両方指定 (例: `c:3:4'g95`) はパースエラー。
- ノート本体と修飾子の間、および修飾子同士の間に空白を入れることはできない。

#### 記法まとめ

| 記法 | 意味 | 例 |
|------|------|------|
| `c:3:4` | 通常（gate_normal適用、velocity 100） | Gate On = 音長×80%、Velocity = 100 |
| `c:3:4'` | スタッカート（gate_staccato適用） | Gate On = 音長×40% |
| `c:3:4.` | 付点音符（音長1.5倍、gate_normal適用） | Gate On = 付点音長×80% |
| `c:3:4.'` | 付点 + スタッカート | Gate On = 付点音長×40% |
| `c:3:4g95` | Gate比率を直接指定（95%） | Gate On = 音長×95% |
| `c:3:4.g30` | 付点 + Gate比率直接指定（30%） | Gate On = 付点音長×30% |
| `c:3:4v127` | Velocity 直接指定（127） | Velocity = 127 |
| `c:3:4.g30v90` | 付点 + Gate 30% + Velocity 90 (g/v は順不同) | Gate On = 付点音長×30%、Velocity = 90 |
| `c:3:4.v90g30` | 同上 (g/v 入替) | Gate On = 付点音長×30%、Velocity = 90 |

#### Gate長の計算

```
gate_duration = note_duration × (gate_percent / 100)
rest_duration = note_duration - gate_duration
```

例: BPM120、四分音符（500ms）、gate_normal: 80 の場合、Gate On: 400ms、Gate Off: 100ms。

#### リトリガーの保証

Gate Off期間を設けることで、連続するノートに対してEG（エンベロープジェネレーター）が毎回Attackフェーズからリトリガーされることを保証する。

`gate_normal: 100`（レガート）の場合はGate Off期間がなくなるため、シンセ側のリトリガー設定に依存する。

#### 最小Gate Off期間

Gate比率の計算結果としてGate Off期間が5ms未満になる場合、最小5msのGate Off期間を確保する（リトリガー保証のため）。ただし `gate_normal: 100` の場合はこの制限を適用しない（意図的なレガート）。

### 7.9 複数行記述

clip内で同じ楽器名の行が続くと、前の行の続きとして**時系列に連結**される。長いclipを読みやすく分割できる。オクターブ・音長の引き継ぎ (carry-over) は行をまたいで維持される。1行に何小節分書くかは自由。

```
// 4小節を1小節ずつ4行で
clip bass_a [bars 4] {
  bass c:3:8 c f::4 g::2
  bass ab:3:8 g eb::4 c::2
  bass c:3:4 eb f g
  bass ab:3:2 g::2
}

// 4小節を2小節ずつ2行で
clip bass_b [bars 4] {
  bass c:3:8 c f::4 g::2 ab:3:8 g eb::4 c::2
  bass c:3:4 eb f g ab:3:2 g::2
}

// 1行で全部書いてもいい
clip bass_c [bars 4] {
  bass c:3:8 c f::4 g::2 ab:3:8 g eb::4 c::2 c:3:4 eb f g ab:3:2 g::2
}
```

連結のルール:

- 行と行の間にコメント行や空行があっても、連続性は維持される (= 連結)
- 行をまたいで `octave` / `duration` / 付点 (`.`) が引き継がれる
- 連結されるのは **同じ楽器名の連続行のみ**。 別の楽器名が現れた時点で、その行は新しい**並列レイヤー** (`current_tick = 0` から開始、 carry-over もリセット) として扱われる

#### 並列レイヤーと `---` セパレータ

複数の行を「**並列に重ねたい**」ときは、別の楽器名を使うか、 `---` (3 文字のハイフンの独立行) を挟む。 `---` の前後は同じ楽器名でも別の並列レイヤーとして扱われる (どちらも `tick 0` から発音、 carry-over はリセット)。

```
clip layered [bars 1] {
  // 同じ chord 楽器を 2 レイヤーに重ねる例
  chord [c:4 e g]:1
  ---
  chord [g:5 b:5 d:6]:1
}

// 別楽器の行は自動的に別レイヤー (--- は不要)
clip mixed [bars 1] {
  lead  c:5:4 d e f
  bass  c:3:1
}
```

`---` の文法ルール:

- ハイフンは厳密に**3文字**。 `--` や `----` はセパレータと見なされない
- 前後の水平方向空白 (スペース、タブ) は許容
- 行末は改行 / EOF / `}` (clip body の終端)
- ドラム clip body 内でも `---` を書けるが、現在は no-op として消費される (将来のレイヤー機能に予約)

ドラムも同様に同じ楽器名の行が連結される。確率行は直前のヒット行にだけ対応する。

```
clip drums_a [bars 2] {
  use tr808
  resolution 16

  bd    x|x|x|x
        ..5...7.
  bd    x.x.|x|x.x.|x
        ....3.......5.

  hh    x.o.x.o.x.o.x.o.
        ..3...5...3...5.
  hh    x.o.x.o.X.o.x.o.
        ..5...7.....3...
}
```

### 7.10 小節ジャンプ (`>N`)

`>N` で強制的にN小節目（1始まり）の頭に現在位置を移動する。ライブコーディング中に小節の計算が合わなくなった時に便利。

```
clip bass_a [bars 4] {
  // >N で指定小節の頭に強制移動
  bass c:3:1 d:3:1 >3 e:3:4 f:3:4 g:3:4 a:3:4 >4 g:3:1
  //   ^^^^^^^^^^^^     1-2小節目
  //              >3  3小節目の頭にジャンプ
  //                 ^^^^^^^^^^^^^^^^^^^^^^^^ 3小節目
  //                                      >4 4小節目の頭にジャンプ
  //                                         ^^^^ 4小節目
}
```

ルール:

- `>N` はN小節目の頭（1始まり）に現在位置を強制移動する
- 現在位置がN小節目より手前 → 休符で埋める
- 現在位置がN小節目より先 → 超過分を切り捨て
- barsの範囲外の `>N` はパースエラー（例: `[bars 4]` で `>5`）

音程楽器 / ドラム / CC ステップ方式のいずれでも使用できる。`|`（拍境界スナップ）とは別の記号なので混乱しない。

```
clip drums_a [bars 4] {
  use tr808
  resolution 16

  bd    x|x|x|x >2 x.x.|x|x.x.|x >3 x|x|x|x >4 x.x.x.x.x.x.x.x.
  snare |x||x   >2 |x||X         >3 |x||x   >4 |x|x.x.X...
}
```

### 7.11 `|` 拍境界スナップ（音程楽器）

音程楽器 (chord / lead / bass 等) の clip 行でも `|` で拍境界に揃えられる。`|` の位置までの累積長 (tick) を見て、次の挙動を行う:

- 累積長が 1 拍未満 → **不足分を休符で埋めて** 次拍境界まで進める
- 累積長が 1 拍を超えている → **直前の拍境界まで切り戻す** (既に書き出した末尾の音を超過分だけ削る)

切り戻しで削られる範囲にかかる音は、次のように扱う:

- 拍境界以降に始まる音 → 鳴らさない
- 拍境界をまたいで鳴る音 → gate の指定にかかわらず、拍境界の 5ms 手前で止める (7.8 の最小Gate Off期間と同じ長さ)。拍境界まで 5ms 未満で始まる音は、始まりと同時に止める
- 拍境界ちょうど、またはそれより前に鳴り終わる音 → 変わらない。gate 100% で拍境界ちょうどに終わる音は、次の音とレガートでつながる

ドラム / CC のセル単位スナップ (`beats_per_step` 換算) と内部実装は異なるが、ユーザから見える意味は同じである。

```
// 不足: 8分音符 × 1 = 半拍。| が次拍境界まで休符で埋める。
//      → 続く d:3 は 2 拍目頭から鳴る
bass c:3:8 | d:3:4

// 超過: 8分 × 5 = 2 拍半。| で直前拍境界まで戻し、5 個目の c を削る
//      → 実質 c c c c の 4 音 (2 拍ぶん) として鳴り、d:3 は 3 拍目頭から
bass c:3:8 c c c c | d:3:4

// 音の途中: 付点4分 = 1 拍半。| で 1 拍目の終わりまで戻し、c はその 5ms 手前で止まる
//      → d:3 は 2 拍目頭から鳴る
bass c:3:4. | d:3:4
```

`|` は 1 拍 (`time` で指定した拍長) 単位でのみ整列する。複数行記述 (7.9) と組み合わせれば、行末にちょうど拍境界が来るよう揃えるのにも使える。

### 7.12 和音（角括弧記法）

角括弧で括ることで同時発音する。同一MIDIチャンネルに複数のノートオンを送る。

```
clip chords_a [bars 2] {
  keys [c:4 eb g bb]:2         // 最初のc:4でo4確定、以降省略可
  keys [f:3 a c eb]:2          // f:3でo3に
  keys [bb:3 d:4 f a]:1        // オクターブまたぎは明示
}

// 2音だけも可
clip fifths [bars 1] {
  keys [c:3 g:3]:2
  keys [f:3 c:4]:2
}
```

### 7.13 コード名記法

書式: `楽器名 コード名:オクターブ:音長`

```
clip chords_named [bars 2] {
  keys cm7:4:2
  keys f7:3:2
  keys bbM7:3:1              // M7 = Maj7 のエイリアス
}

// Maj と M は両方使える
clip chords_alias [bars 2] {
  keys cMaj7:4:2             // Maj7
  keys cM7:4:2               // M7（同じ意味）
}
```

コード名サフィックス:

| サフィックス | エイリアス | 意味 |
|-------------|-----------|------|
| `M` | `Maj` | メジャー |
| `M7` | `Maj7` | メジャーセブンス |
| `m` | — | マイナー |
| `m7` | — | マイナーセブンス |
| `7` | — | ドミナントセブンス |
| `dim` | — | ディミニッシュ |
| `dim7` | — | ディミニッシュセブンス |
| `aug` | — | オーギュメント |
| `M7#5` | `Maj7#5` | オーギュメントメジャーセブンス |
| `m7b5` | — | ハーフディミニッシュ |
| `mM7` | `mMaj7` | マイナーメジャーセブンス |
| `sus4` | — | サスフォー |
| `sus2` | — | サスツー |
| `6` | — | シックス |
| `m6` | — | マイナーシックス |
| `9` | — | ナインス |
| `m9` | — | マイナーナインス |
| `add9` | — | アドナイン |
| `13` | — | サーティーンス |
| `m13` | — | マイナーサーティーンス |

`/` は将来のオンコード（分数コード）用に予約する。

角括弧記法とコード名記法は混在可能。

```
clip chords_mixed [bars 2] {
  keys cm7:4:2
  keys [f:3 a:3 c:4 eb:4]:2    // ボイシングにこだわりたい箇所だけ個別指定
  keys bbM7:3:1
}
```

### 7.14 アルペジオ

和音の後に `arp(方向:音価)` を付けると、構成音を1音ずつ順に鳴らす。**和音は角括弧記法（`[c eb g]`）でもコード名（`cm`, `cm7` など）でもよい**。

```
keys cm7:4:4 arp(up:32)
//         ^ 全体の長さ（4分音符）
//                  ^^ 1音の長さ（32分音符）
```

```
clip arp_a [bars 1] {
  keys [c:4 eb g bb]:1 arp(up:16)       // 1小節を16分音符の上昇で埋める
}

clip arp_b [bars 1] {
  keys cm7:4:2 arp(down:16)             // 2拍ずつ
  keys fm7 arp(updown:16)               // o4 と :2 を引き継ぐ
}

clip arp_c [bars 1] {
  keys [c:4 e g]:1 arp(random:8)        // 1音ごとに抽選
}

clip arp_d [bars 1] {
  keys cm7:4:4. arp(up:16) g7:4:8 r:2   // 全体が付点4分音符
  ---
  keys [c:3 g]:1 arp(up:8.)             // 1音が付点8分音符
}
```

- 方向: `up`（上昇）, `down`（下降）, `updown`（往復）, `random`（ランダム）
- 音価: `4`, `8`, `16`, `32`, `64` 等。付点は `16.` のように書く。省略はできない。`0` は構文エラーになる
- 括弧の中には空白を入れてもよい: `arp( up : 16 )`

#### 長さの決まり方

| | 書く場所 | 省略したとき |
|---|---|---|
| 全体の長さ | 和音の音長（`cm7:4:4` / `[c e g]:4`） | 直前の音長を引き継ぐ（7.6） |
| 1音の長さ | `arp` の音価 | エラー |

- 全体の長さが埋まるまで、構成音の並びを**繰り返す**。4分音符の `[c:4 e g]:4 arp(up:32)` は `c e g c e g c e` の8音になる。
- 並びの途中でも全体の長さで打ち切る。最後の音がはみ出す場合は、収まる長さに短くする。
- 並びは和音ごとに先頭の音から始まる。
- 付点は和音側と `arp` 側で独立している。
- 後続の音符に引き継がれるのは和音側の音長で、`arp` の音価は引き継がれない。
- `'` / `gN` / `vN`（7.8）は和音側に付け、構成音の1音ずつに効く: `cm7:4:4g50v90 arp(up:16)`

#### 方向ごとの並び

- `up` / `down` / `updown` は音の高さの順に並べる。書いた順番は影響しない。
- `updown` は両端を二度鳴らさない（例: `[c e g]` → `c e g e c e g e …`）。
- `random` は1音ごとに独立して抽選し、ループ毎に選び直す。**同じ高さの音は続けて鳴らさない**。オクターブが違えば、同じ音名でも続けて鳴ることがある。
  - この規則は、間を空けずに続く `random` 同士の継ぎ目と、clip のループの継ぎ目にも適用する。休符や普通の音符を挟んだ場合は適用しない。
  - 構成音が実質1種類しかない場合は、同じ音を鳴らし続ける。

#### 旧記法からの移行

以前の `arp(up, 16)` と `arp(up)` は構文エラーになる。

| 旧記法 | 新記法 |
|---|---|
| `cm7:4:1 arp(up, 16)` | `cm7:4:1 arp(up:16)`（1巡で終わらず、全音符の長さまで繰り返す） |
| `cm7:4:16 arp(up)` | `cm7:4:4 arp(up:16)` |
| `(cm7 arp(up, 16))*4` | `cm7:4:1 arp(up:16)` |

### 7.15 ドラム（ステップシーケンサー記法）

`use` でkitを指定し、`resolution` で1文字あたりの音符解像度を設定する。`resolution` は4以上で、3以下は構文エラーになる。

```
clip drums_a [bars 1] {
  use tr808
  resolution 16          // 1文字 = 16分音符

  bd    x|x|x|x
  snare |x||x
  hh    x.o.x.o.x.o.x.o.
}
```

#### ヒット記号

| 記号 | 意味 | MIDIベロシティ |
|------|------|----------------|
| `x` | 通常ヒット | 100 |
| `X` | アクセント | 127 |
| `o` | ゴーストノート | 40 |
| `.` | 休符 | - |

パターン文字列中のスペースは無視される。視認性向上のため自由にスペースを挿入できる。

ドラム行（ヒット行・確率行）の末尾には `//` コメントを書けない（解析エラーになる）。コメントは別の行に書くこと。

```
// すべて同じ意味
bd    x...x...x...x...
bd    x.  x.  x.  x.  x.  x.  x.  x.
bd    x...  x...  x...  x...
```

#### `|` 拍境界スナップ

`|` は現在位置を拍境界 (resolution 16 なら 4 セル境界、resolution 8 なら 2 セル境界) に揃える。直近の `|`/行頭から `|` 直前までのセル数を `beats_per_step` で換算し、次のように処理する:

- セル数 ≤ 1 拍分 → **不足分を `.` (休符) で埋めて** 次拍境界まで進める
- セル数 > 1 拍分 → **直前の拍境界まで切り落とす** (超過セルを捨てる)

不足のみのケースは従来挙動と同じ:

```
bd    x|x|x|x
// 展開: x...x...x...x...

snare |x||x
// 展開: ....x.......x...
```

- 先頭の `|` は最初の拍を丸ごと休符にする
- 連続する `||` は拍を丸ごとスキップ

超過のケースでは、`|` 直前のセルを拍境界まで切り戻す:

```
bd    x.x.x.x.x. |
// 5 セル (1 拍 + 1 セル) → 直前拍境界まで切り戻して 4 セルに
// 展開: x.x.x.x.

bd    xxxxx |
// 同じく超過 1 セルぶん切り戻して 4 セルに
// 展開: xxxx
```

#### `>N` 小節ジャンプ

セクション 7.9 の `>N` をドラム行でも使える。スペースの有無は任意。

```
clip drums_jump [bars 4] {
  use tr808
  resolution 16

  // スペース挟んでも、詰めても同じ意味
  bd    x. x. >3 xx xx
  snare x.x.>3xxxx
}
```

`|` (拍境界スナップ) と `>N` (小節ジャンプ) は別記号で、両者を同じ行に混在させても問題ない。

#### 繰り返し

`()*N` でステップパターンを繰り返す。音程楽器の繰り返し記法（セクション7.6）と共通。

```
hh    (x.x.)*4              // x.x. を4回繰り返す
hh    (x.o.)*3 xxxx         // 最後の拍だけ変える
```

セクション 7.6 と同じく、`(`/`)`/`*`/数字の境界に空白 (スペース・タブ・改行) を任意個数挟める。`*N` を省略した `(...)` は単なるグルーピングとして中身がそのまま展開される (`(x.x.)` ≡ `x.x.`)。

#### 確率行

ヒット行の直下に、ステップごとの発音確率を記述できる（任意）。

```
clip drums_a [bars 1] {
  use tr808
  resolution 16

  hh    x.o.x.o.x.o.x.o.
  // 確率: ゴーストを間引いてランダム感を出す
        ..5...7...3...5.
}
```

- 数字 `1`-`9` = 10%-90%
- `.` またはスペース = 100%（省略可）
- `0` = 0%（実質ミュート）
- ヒットがない位置の数字は無視される
- 確率行を省略すれば全て100%
- 判定はループのたびに毎回行う
- `|` 拍境界スナップが使える。不足は `.`（100%）で埋め、超過は直前拍境界まで切り落とす。ヒット行と同じ展開ルール
- `>N` 小節ジャンプが使える。ヒット行と同じ展開ルール
- `()*N` 繰り返しが使える。ヒット行と同じ展開ルール
- パターン文字列中のスペースは無視される。ヒット行と同様に自由にスペースを挿入できる

```
clip drums_a [bars 1] {
  use tr808
  resolution 16

  // |で確率行を揃えられる
  bd    x|x|x|x
        .5|.7|.3|.5|

  // ()*Nで確率パターンを繰り返す
  hh    (x.o.)*4
        (..5.)*4
}
```

### 7.16 CCオートメーション

instrumentに定義したCCエイリアスを使って、clip内でMIDI Control Changeメッセージを送信する。ステップ方式と時間指定+補間方式の2種類がある。

#### ステップ方式

1 ステップは 16 分音符固定（1 小節 = 16 ステップ、4/4 の場合）。値は0-127（10進数）。
音程楽器の clip には `resolution` 行を書けない（`resolution` はドラム clip 専用）。

```
clip bass_a [bars 1] {
  bass c:3:8 c f::4 g::2

  // 16ステップで値を指定
  bass.cutoff    0 10 20 30 40 50 60 70 80 90 100 110 120 127 127 127
  bass.resonance 40 40 40 40 60 60 60 60 80 80 80 80 127 127 127 127
}
```


ステップ方式ではドラムと同じセル列メタトークンが使える:

| 記号 | 意味 |
|------|------|
| `0`-`127` | その step で CC 値を送出する |
| `.` | **その step では CC を送出しない**（ホスト側の値を保持） |
| `\|` | 拍境界スナップ。不足は `.` (= 送出しない) で埋め、超過は直前拍境界まで切り落とす |
| `>N` | N 小節目の頭にジャンプ。drum と同じセマンティクス |
| `(...)*N` | グルーピングと繰り返し |

`.` を使うと「ノートの位置でだけ CC を動かす」表現が直感的に書ける。

```
clip bass_sync [bars 1] {
  bass    c:3:8 c f::4 g::2

  // 音の発音と同期して cutoff を変えたい (= ノートと同じ位置にだけ値を置く)
  bass.cutoff 30 . . 60 . . . . 90 . . . . . . .
  //          ^^^^^^^ 1 拍目で 30、4 ステップ目で 60、9 ステップ目で 90 に変化
  //          途中の `.` ではメッセージを送らないため、ホスト側の値が保持される
}
```

繰り返しや小節ジャンプも組み合わせられる:

```
clip bass_pattern [bars 4] {
  bass (c:3:8 c f::4 g::2)*4

  // 1 小節ぶんのパターンを 4 回繰り返す
  bass.cutoff (30 . . 60 . . . . 90 . . . . . . .)*4

  // 3 小節目だけ別パターンに飛ばしたい
  bass.resonance 40 . . . 60 . . . >3 80 . . . 127 . . .
}
```

#### 時間指定方式

`値@小節.拍` で任意のタイミングにCC値を送信する。

```
clip bass_b [bars 4] {
  bass c:3:8 c f::4 g::2

  // ポイント指定（即座に値が変わる）
  bass.cutoff 0@1.1 64@2.1 127@3.1 64@4.1

  // 線形補間: - で繋ぐ（間の値を自動生成）
  bass.cutoff 0@1.1-127@3.1 64@4.1

  // アルゴリズム切り替え: 2小節目の頭でバンと変える
  mod_osc.algorithm 0@1.1 64@2.1 127@3.1
}
```

`-` で繋ぐと、2点間を線形補間してCCメッセージを段階的に送信する。補間の送信間隔はエンジンが自動で決定する。

#### 指数カーブ補間

`-` の代わりに `-exp` を使うと指数カーブで補間する。フィルターのカットオフなど、対数的に変化するパラメータに向いている。

```
clip bass_c [bars 4] {
  // 線形補間
  bass.cutoff 0@1.1-127@4.4

  // 指数カーブ（ゆっくり上がって最後に急上昇）
  bass.cutoff 0@1.1-exp127@4.4
}
```

#### 両方式の混在

同じclip内でステップ方式と時間指定方式を別々のCCパラメータに使える。同じCCパラメータに両方式を混在させることはできない。

```
clip bass_mix [bars 2] {
  bass c:3:8 c f::4 g::2

  // cutoffはステップ方式
  bass.cutoff 0 10 20 30 40 50 60 70 80 90 100 110 120 127 127 127

  // パンは時間指定方式
  pad.pan 0@1.1-127@2.4
}
```

---

## 8. シーン定義 (scene)

同時に鳴らすclipの組み合わせを定義する。

```
scene intro {
  drums_a
  bass_a
}

scene verse {
  drums_a
  bass_a
  lead_a
}
```

### 8.1 確率

clip名の後に数字（1-9）を付けると発音確率を指定できる。ループごとに判定する。

確率の数字は改行をまたいでも読まれる。clip名の次の行が数字（1-9）だけで始まると、前の clip の確率として扱われるので注意する。

```
scene verse {
  drums_a
  bass_a
  lead_a 7                   // 70%の確率で鳴る
  chords_a 5                 // 50%
}
```

- `1`-`9` = 10%-90%
- 省略 = 100%

### 8.2 シャッフル

`|` で複数のclip候補を並べると、ループごとにランダムに1つ選ばれる。

```
scene chorus {
  drums_a | drums_funk       // ループごとにどちらかが鳴る
  bass_a
  lead_a
  chords_a | chords_open     // コードも毎回変わる
}
```

### 8.3 重み付きシャッフル

`*N` で重みを指定する。

```
scene verse_v2 {
  drums_a*3 | drums_funk     // drums_a 75%, drums_funk 25%
  bass_a
}
```

### 8.4 テンポ変化

scene内でテンポの変化を指定できる。

```
// ループごとに+5bpm
scene buildup {
  drums_a
  bass_a
  tempo +5
}

// リテラル値で固定に戻す
scene drop {
  drums_a
  bass_a
  tempo 120
}
```

評価タイミングと構文の詳細は §4 参照。要点:
- 適用は **scene のループ完了境界** で 1 回。1 ループの最中に bpm は変わらない。
- `+N` / `-N` は累積、`N` （絶対値）は毎ループ N に再セット（冪等）。
- 符号と数値の間には行内空白を任意個数挟める（`tempo + 5`, `tempo +  \t  5` 等）。改行は不可。

### 8.5 組み合わせ

確率、シャッフル、テンポ変化は組み合わせ可能。

```
scene breakdown {
  drums_a | drums_poly
  bass_a 6                                // 60%で鳴る
  arp_a | arp_b | arp_c 8                 // 3つからランダム選択、さらに80%の確率
  tempo +2                                // じわじわ加速
}
```

### 8.6 初期ミュート（mute 前置）

scene 内の clip 行の先頭に `mute` を前置すると、その scene が active 化された時点で**該当 clip を mute された状態でロード**する。tick は他の clip と揃った状態で進み、後から `unmute <clip>` するだけで位相を保ったまま即合流できる。

```
scene verse {
  drums_a
  mute bass_a                // verse では bass_a は最初から mute
  lead_a
}

scene chorus {
  drums_a
  bass_a                     // chorus では unmute された状態で開始
  lead_a
}
```

- `mute` 前置はシャッフル候補や確率と**併用可能**:

  ```
  scene breakdown {
    mute drums_a | drums_poly  // どちらが選ばれても mute された状態でロード
    mute lead_a 7              // 70%で発火する候補だが、初期状態は mute
  }
  ```

- 動的な切替は従来通りトップレベルの `mute <clip>` / `unmute <clip>` で行う（§10.3.2）。
- `unmute` 前置は**サポートしない**（デフォルトが unmuted のため）。
- 別 scene へ切り替えると、新しい scene の `mute` 前置宣言で**再初期化**される。前 scene 上で動的に変更された mute 状態は引き継がれない。

---

## 9. セッション定義 (session)

シーンの再生順序をまとめて定義する。曲全体の構成を記述できる。

```
session main {
  intro [repeat 4]
  verse [repeat 8]
  chorus [repeat 8]
  verse [repeat 8]
  chorus [repeat 16]
  outro                    // 回数省略 = 1回
}
```

sessionもevalで上書きできる。上書きすると次のシーン切り替わり時から新しい構成に変わる。

#### 更新起因の4小節グリッド前倒し（§7 と同じグリッド）

session 再生中に、その session が参照している要素 — 使用中 clip / 再生中 scene の構成 / session 定義そのもの — が eval で上書きされた場合、現在再生中の scene を**そのループ（bars）を再生しきるまで待たず**、§7 と同じ **4小節グリッド（曲頭から演奏した小節数）の直近の区切り**で次のエントリ（別 scene）へ強制的に切り替える。長い bars の scene でも切替までの待ちは最大4小節に収まる。

- **トリガー**: ① 再生中 scene が使う clip の上書き、② 再生中 scene の構成（`scene` 定義）の上書き、③ 再生中 session 定義の上書き、のいずれか。更新が無ければ通常どおり各エントリの `[repeat N]` / `[loop]` を最後まで消費する（前倒しは起きない）。
- **repeat の扱い**: 前倒し遷移では現在エントリの残り `[repeat]` を破棄して次エントリへ進む。`[loop]` エントリ（通常は次に進まない）も、更新起因のときは次エントリへ強制的に進む。
- **session 定義上書き時**: pending として積まれた新 session 定義は、従来どおり**エントリ境界**で新 runner へ差し替わる。前倒し遷移はそのエントリ境界を4小節グリッドへ早めるだけで、差し替えタイミングのセマンティクス自体は変えない。
- clip 単位の差し替え（§7）と session の scene 前倒し遷移は、いずれも同じ `transport_tick`（曲頭から演奏した tick）の4小節グリッドで判定され、互いに揃う。

session内のシーンに `[loop]` を付けると、そのシーンで無限ループし次に進まない。次に進ませるには新しいplayをevalする（または上記の更新起因の前倒し遷移）。

```
session jam {
  intro [repeat 4]
  verse [loop]             // ここで止まる。手動で次に進む
  chorus [repeat 8]
  outro
}
```

---

## 10. 再生制御

### 10.1 シーン再生

```
// 1回再生 (デフォルト)
play verse

// リピート指定
play chorus [repeat 8]

// 無限ループ
play verse [loop]
```

- `play シーン名` — 1回再生して停止
- `play シーン名 [repeat N]` — N回繰り返して停止
- `play シーン名 [loop]` — 無限ループ。次のplayをevalするまで続く

### 10.2 セッション再生

```
// 1回再生
play session main

// セッション全体を無限ループ（最後まで行ったら先頭に戻る）
play session main [loop]

// セッション全体をN回繰り返す
play session main [repeat 3]
```

- `play session` の後には session 名が必須。名前のない `play session` や `play session [loop]` は構文エラーになる（このため、`session` という名前の scene は `play` で再生できない）
- `session` で始まるだけの名前は scene 名として扱う。`play session_a` は scene `session_a` を再生する

### 10.3 停止

```
// 全停止（tick・位相をリセット、active_scene を解放）
stop

// 現在再生中の scene / session 名と一致するときのみ全停止（不一致は no-op）
stop verse
stop main

// 特定 clip をミュートしたいときは §10.3.2 の `mute <clip>` を使う
// （`stop <clip>` は Issue #43 で削除済み。以前の `stop drums_a` は `mute drums_a` 相当）
```

`stop ` の後の LSP 補完は、定義済みの scene 名と session 名を出す。

### 10.3.1 一時停止と再開（pause / resume）

tick（時間）を凍結したまま、あとで「その時点から」再開したい場合に使う。`stop` との違いは位相（ループ内の現在位置）が維持される点。詳しい比較は §10.4 を参照。

```
// 全体を一時停止（tick 凍結、AllNotesOff を送信）
pause

// 続きから再開
resume

// 名前指定：現在再生中の scene / session 名と一致する時のみ全体 pause
pause verse            // verse を再生中なら全体 pause、それ以外なら no-op
pause main             // session "main" を再生中なら全体 pause

// clip 名を指定すると、その clip だけ凍結する（他の clip は進み続ける）
pause drums_a          // drums_a だけ tick 凍結、他 clip は継続
resume drums_a         // drums_a を凍結位置から再開

// 名前指定の resume は Paused 中の prev 名と一致時のみ全体 resume
resume verse           // Paused の prev が verse なら全体 resume
```

- `pause` / `resume` — 引数なしで全体を操作
- `pause <scene/session>` / `resume <scene/session>` — 名前一致時のみ全体を操作。不一致は **no-op**（§11 方針で再生を止めない）
- `pause <clip>` / `resume <clip>` — 該当 clip 単位で操作。active_scene に無い clip 名は **no-op**
- 名前不一致時は eval 結果として `PausedNoop { reason }` / `ResumedNoop { reason }` が返る。LSP 診断で事前に Warning を出す
- LSP は `pause ` / `resume ` の後の補完に、定義済みの scene / session / clip 名を出す

### 10.3.2 クリップのミュートと解除（mute / unmute）

tick を進めたまま発音だけ止めたい（位相を維持したい）場合に使う。DAW のクリップ mute と同等の挙動で、`unmute` で即座に位相を合わせたまま再合流する。`pause <clip>` が tick ごと凍結するのに対し、`mute <clip>` は tick を進めるため他クリップとの拍の揃いが崩れない。

```
// active_scene 内の clip だけをミュート（tick 継続、AllNotesOff を送信）
mute drums_a

// ミュート解除（位相は維持されたまま即座に鳴り始める）
unmute drums_a
```

- `mute <clip>` / `unmute <clip>` — **clip 専用**コマンド。scene / session 名は受け付けない
- 引数なしの `mute` / `unmute` はパースエラー（scene/session 全体の制御は `stop` / `pause` を使う）
- active_scene に存在しない clip 名は **no-op**（`MutedNoop { reason }` / `UnmutedNoop { reason }` を返す）
- LSP 診断で未定義 clip 名に対して Warning を事前表示する
- LSP は `mute ` / `unmute ` の後の補完に、定義済みの clip 名を出す
- `unmute` は既に mute されていない clip に対してもべき等（単に `Unmuted` を返す）
- scene 定義側で**初期 mute 状態**を宣言したい場合は §8.6「初期ミュート（mute 前置）」を参照。トップレベル `mute <clip>` は **動的な実行時切替**、scene 内 `mute` 前置は **scene activate 時の初期状態**、と役割が分かれる。

### 10.4 再生制御の semantics（stop / pause / mute）

> **実装ステータス**:
> - `stop` / `stop <scene>` / `stop <session>` は実装済み
> - `stop <clip>` は **削除済み**（Issue #43）。以前の挙動は `mute <clip>` に移行
> - `pause` / `resume` は **実装済み**（§10.4.1 の表の pause/resume 行すべて、Issue #44）
> - `mute <clip>` / `unmute <clip>` は **実装済み**（Issue #43）
> - MIDI 実機出力は Issue #48 で `--midi-device <port>` 指定時に有効化。
> - Issue #49 で **複数 device への MIDI 振り分けルーティングを実装**。DSL の
>   `device` ブロックが複数あれば、各 device への個別接続が起動時に作られ、
>   `instrument.device` / `kit.device` に基づいて MIDI イベントが振り分けられる。
>   詳細は §1.2「複数 device への振り分けルーティング」を参照。
> - Issue #50 で **MIDI System Real-Time Start (0xFA) / Stop (0xFC) 送出を実装**。
>   `play` / `stop` 実行時に、`device` ブロックで `transport = true`（既定値）
>   と指定された device すべてへ送られる。詳細は §10.5 を参照。
> - PR #88 で **MIDI System Real-Time Timing Clock (0xF8) を 24 PPQN で送出**。
>   `play` 〜 `stop` の間、`transport = true` な device に 1 拍 24 個のレートで
>   流れる。Start (0xFA) と同じ step で最初の Clock が送出されるため、外部機材は
>   仕様通り Start 直後から sync を開始できる。詳細は §10.5 を参照。
> - MIDI トランスポートメッセージのうち Continue (0xFB)、
>   Song Position Pointer (0xF2) 送出は今後の Issue で対応予定。

lcvgc には「再生を止める」ための**独立した 3 種類の操作**がある。それぞれ tick（時間）・音・位相（ループ内の現在位置）への作用が異なる。

#### 10.4.1 全操作の挙動比較

| 操作 | 対象 | tick | 音 | 位相 | active_scene | 再開方法 |
|---|---|---|---|---|---|---|
| `play <scene/session>` | 全体 | 0 から開始 | 鳴り始める | リセット | build される | - |
| `stop` | 全体 | 止まる | AllNotesOff | リセット（次回 0 から） | 解放 | `play` で頭から |
| `stop <scene/session>` | 名前一致時のみ全体 | 止まる | AllNotesOff | リセット | 解放 | `play` で頭から |
| `pause` | 全体 | 止まる | AllNotesOff | **維持（凍結）** | 保持 | `resume` で続きから |
| `pause <session>` | 名前一致時のみ全体 | 止まる | AllNotesOff | 維持（凍結） | 保持 | `resume [<session>]` で続きから |
| `pause <scene>` | 名前一致時のみ全体 | 止まる | AllNotesOff | 維持（凍結） | 保持 | `resume [<scene>]` で続きから |
| `pause <clip>` | clip | その clip だけ止まる | AllNotesOff（該当ch） | その clip だけ凍結 | 保持 | `resume <clip>` で続きから |
| `resume` | 全体 | 再開 | 鳴り始める | - | - | - |
| `resume <session>` | 名前一致時のみ全体 | 再開 | 鳴り始める | - | - | - |
| `resume <scene>` | 名前一致時のみ全体 | 再開 | 鳴り始める | - | - | - |
| `resume <clip>` | clip | 再開 | 鳴り始める | - | - | - |
| `mute <clip>` | clip | **進む** | AllNotesOff（該当ch） | 維持 | 保持 | `unmute <clip>` で即合流 |
| `unmute <clip>` | clip | 進む | 鳴り始める | - | - | - |

**名前不一致時の挙動**（§11 方針：再生は止めない）:

| 状況 | 挙動 |
|---|---|
| `pause <name>` で name が現在の scene/session/active_scene の clip のいずれにも該当しない | no-op（状態不変）。eval 結果として `PausedNoop { reason }` が返る。LSP 診断で事前に Warning 表示 |
| `resume <name>` で name が Paused の prev scene/session 名・active_scene の clip のいずれにも該当しない | no-op。eval 結果として `ResumedNoop { reason }` が返る。LSP 診断で事前に Warning 表示 |
| `mute <name>` / `unmute <name>` で name が active_scene の clip に該当しない | no-op。eval 結果として `MutedNoop { reason }` / `UnmutedNoop { reason }` が返る。LSP 診断で未定義 clip を Warning 表示 |
| `stop <name>` で name が現在の scene/session 名と一致しない | no-op（StateManager に委譲され状態不変） |
| `resume` を Paused でない状態で実行 | no-op（`ResumedNoop { reason: "not paused" }`） |
| `pause` を Stopped 状態で実行 | no-op（`PausedNoop { reason: "nothing is playing" }`） |
| Paused 中の `pause` 再実行 | no-op（二重 Paused は発生しない） |
| Paused 中の `stop` | Paused を解除して Stopped に遷移 |
| Paused 中の `stop <name>` | prev scene/session 名と一致すれば Stopped に遷移、不一致なら no-op |
| Paused 中の `play <scene/session>` | Paused を解除して新規再生（tick 0 から）|

**個別 `pause <clip>` と全体 `resume` の関係**: 全体 `resume` は active_scene の全 clip を resume するため、個別に `pause <clip>` されていた clip も同時に resume する（pause/resume の対称操作）。特定 clip だけ個別に凍結し続けたい場合は、`resume` 後に再度 `pause <clip>` する。

#### 10.4.2 clip 対象操作の違い

clip 1 本を対象にした操作の差分整理：

| 操作 | tick | 音 | 用途 |
|---|---|---|---|
| `stop <clip>` | — | — | **存在しない**（Issue #43 で削除。以前の挙動は `mute <clip>` に移行） |
| `pause <clip>` | 止まる | 消える | 後で「**その時点から**」再開したい |
| `mute <clip>` | 進む | 消える | 後で「**位相を合わせたまま**」再合流したい（DAW の clip mute と同等） |

#### 10.4.3 tick × 音の 2 軸マトリクス（clip 対象時）

|  | 音あり | 音なし |
|---|---|---|
| tick 進む | 通常再生 | `mute` |
| tick 止まる | （該当操作なし） | `pause` |

#### 10.4.4 位相（phase）とは

**位相**は「**ループの中での現在位置**（何拍目・どの tick にいるか）」を指す。lcvgc では clip が独自の `total_ticks` を持ちループするため、他クリップとの拍の揃い方が位相で決まる。

##### 例: `drums_a` を 4 拍ループ、今 3 拍目を再生中とする

```
drums_a: |1---2---3---4---|
              ↑ 今ここ（位相 = 3拍目）
```

##### `mute <clip>` した場合（位相維持）

```
drums_a: |1---2---3---4---|1---2---3---4---|
              ↑ mute    ↑ unmute
                        ここから鳴り始める = 4拍目
```

- 他のクリップと拍が揃ったまま、自然に復帰する
- DAW（Ableton など）のクリップ mute と同等の挙動
- ミキサーのフェーダーを一瞬下げて戻すのと同じ感覚

##### `pause <clip>` した場合（位相凍結）

```
drums_a: |1---2---3-[凍結]...[凍結]3---4---|
              ↑ pause          ↑ resume
                               3拍目から再開
```

- 他のクリップは進んでいるので、resume 時点で他クリップの何拍目に重なるかは resume タイミング次第
- 他クリップとの位相関係は pause 時点から**ズレる**（意図した挙動）
- 手動でタイミングを合わせたい場合や、特定クリップだけ時間を止めて使うソロ表現に有用

##### `stop` / `play` した場合（位相リセット）

```
drums_a: |1---2---3-[停止]  ...  1---2---3---4---|
              ↑ stop           ↑ play
                               1拍目から
```

- tick 0 からやり直し
- 完全に止めて再構成したい時に使う

#### 10.4.5 選択指針

| やりたいこと | 使う操作 |
|---|---|
| この drum を一旦消したい、でもタイミングは崩したくない | `mute <clip>` |
| この drum を時間ごと止めて、後で手動で頭合わせしたい | `pause <clip>` |
| 完全に止めてやり直したい | `stop` |
| 曲全体を一時停止して、続きから再開したい | `pause` → `resume` |

---

### 10.5 MIDI トランスポートメッセージの送出（Start / Stop / Timing Clock）

外部のシーケンサーやドラムマシンを lcvgc 起点で同期制御するため、`play` / `stop` 実行時に該当する MIDI System Real-Time メッセージを `transport = true` の device に送出する (Issue #50)。さらに `play` 〜 `stop` の間は MIDI Timing Clock (`0xF8`) を **24 PPQN** で送出し、外部機材がテンポ同期できるようにする (PR #88)。

#### DSL コマンドと送出バイトの対応

| DSL コマンド | 送出されるバイト | 名称 | 送出タイミング |
|---|---|---|---|
| `play <scene/session>` | `0xFA` | Start | `play` 評価時に 1 回 |
| `stop` / `stop <scene>` / `stop <session>` | `0xFC` | Stop | `stop` 評価時に 1 回 |
| （`play` 後 `stop` まで） | `0xF8` | Timing Clock | 24 PPQN（1 拍 24 個） |

`pause` / `resume` の Continue (`0xFB`)、Song Position Pointer (`0xF2`) は本 §ではスコープ外。

#### `transport` フラグの意味

`device` ブロックの `transport` フィールド (§1) は、その device に対してトランスポートメッセージ（Start / Stop / Timing Clock）を送出するかどうかを制御する:

- `transport true` （または省略時）: `play` / `stop` 評価時に Start / Stop が送出され、再生中は 24 PPQN で Timing Clock が流れる。
- `transport false`: トランスポートメッセージは一切送出されない（Clock も含む）。ノート等の通常イベントは引き続き送出される。

#### 送出経路

1. `play` 評価時: scene/session の構築に成功した直後、`transport = true` の全 device に対し `MidiMessage::Start` を「送出キュー」に積む。失敗した場合（未知の scene/session など）は積まない。
2. `stop` 評価時: target の名前一致に依らず、`transport = true` の全 device に対し `MidiMessage::Stop` を「送出キュー」に積む。
3. `PlaybackDriver::step_once` は冒頭で、`active_scene` が `Some` かつ内部 `Clock::is_clock_tick(current_tick)` が真の tick に対し、`transport = true` な全 device 宛に `MidiMessage::Clock` を送出キューに追加する。tick 0 でも真になるため、Play 直後の最初の step で Start と最初の Clock が同じ step で送出される（MIDI 仕様の「Start 直後の最初の Clock が beat 0」要件を満たす）。
4. キュー全体を取り出し、device 名をキーに対応する `MidiSink` へ送出する。sink マップに存在しない device 名のキューエントリは warn ログを出してドロップする（エンジンは停止しない）。
5. Start は同 tick の通常イベントより前に送出される。Stop は AllNotesOff と並ぶ stop 系の片付け処理として送られる。Clock は Start と同じ送出フェーズで流れる。

#### Timing Clock の周期計算

- 内部 PPQ を 24 で割った値が「Clock 1 個分の tick 数」になる（`Clock::clock_period_ticks()`）。
- 既定 PPQ=480 のとき周期は 20 ticks/clock。BPM=120 なら約 20.83 ms 周期。
- 内部 PPQ が 24 の倍数でない場合は割り切れないため、`clock_period_ticks()` は `0` を返し Clock 送出は無効化される。実運用ではこのケースは想定しない（既定 480 / 96 / 24 などはすべて 24 の倍数）。
- テンポ変更は 1 拍あたりの実時間にしか影響しない（24 個/拍は不変）。`PlaybackDriver` は毎 step で `clock_snapshot()` を読むため、テンポ変更は次 step から自動反映される。

#### 後方互換

- `transport` 省略時の既定値は `true` のため、PR #88 以前の DSL を変更なしで読み込んでも、登録済み device すべてに `play` / `stop` でトランスポートメッセージと再生中の Timing Clock が送られる。送出させたくない device は明示的に `transport false` を指定する。

---

## 11. エラーハンドリング

基本方針: **音は絶対に止めない**。全てのエラーは「通知はするが、再生には影響しない」。

### 11.1 eval失敗

エンジンの内部状態は一切変更しない。直前の状態で再生を継続する。エラーはNeovimのeval結果ウィンドウに表示するだけ。

### 11.2 未定義の参照

sceneでまだevalされていないclip名を参照している場合、そのスロットだけ無音にする。他のclipは鳴る。後からそのclipをevalすれば次のループ頭から鳴り始める。

```
scene verse {
  drums_a          // 定義済み → 鳴る
  bass_a           // 未定義 → 無音（エラーにしない）
  lead_a           // 定義済み → 鳴る
}
```

### 11.3 削除操作

削除という操作は用意しない。上書きのみ。空にしたければ空のclipでevalする。

### 11.4 エンジン内部のパニック

Rustのパニックはcatchし、MIDIクロックと現在の再生状態を維持する。ログにスタックトレースを出力する。

### 11.5 MIDI出力エラー

MIDIポートが消えた場合（USB抜け等）、そのdeviceへの出力だけスキップし他のdeviceは鳴らし続ける。ポートが戻ったら自動で再接続を試みる。

### 11.6 Neovim接続断

エンジンはそのまま再生を続ける。Neovimを再起動して再接続すれば続きからコーディングできる。

---

## 12. 文法ルールまとめ

- 各ブロック（device, instrument, kit, clip, scene, session, tempo, play, stop, pause, resume, mute, unmute, include, var）は独立してパース・eval可能
- 同名のブロックをevalすると上書きされる
- clipを上書きすると、そのclipを使用中のsceneはtransport起点から数えた4小節グリッドの頭で新しい内容に一斉に切り替わる（長いclipでも最大4小節で反映。現状4/4専用）
- sessionを上書きすると、次のシーン切り替わり時から新しい構成に変わる
- barsを超過した場合はエラーではなく切り捨て（ワーニング表示）
- `>N` で小節頭への強制ジャンプが可能
- 同じ楽器名の行は連結される（複数行記述）。1行あたりの小節数は自由
- コメントは `//` で行末まで、または `/* ... */` で複数行一括（ネスト対応）
- 音名は全て小文字: `c c# db d d# eb e f f# gb g g# ab a a# bb b`
- シャープは `s` 形式でも書ける（`cs`=`c#`, `ds`=`d#`, `fs`=`f#`, `gs`=`g#`, `as`=`a#`）。`csus4` は C sus4、C# sus4 は `cssus4` / `c#sus4`
- scale は `<ルート音>_<スケールタイプ>` の 1 語で書く（`scale c_minor`, `[scale cs_dorian]`）
- 音程楽器のオクターブと音長は直前の値を引き継ぐ（clip先頭のデフォルトは o4, :4）。行をまたいでも維持される
- clipオプション `[>>]` / `[<<]` でclip全体を1オクターブ単位で上下シフトできる（合算可・ピッチド clip 専用・範囲外はコンパイルエラー）
- 単音・コード名ともに `:` 区切りの3セクション形式で統一（`c:3:8`, `cm7:4:2`）。`::` でオクターブ省略+音長変更（`c::8`, `cm7::1`）
- `/` は将来のオンコード（分数コード）用に予約
- コード名サフィックスの `Maj` と `M` は同じ意味（エイリアス）
- 和音内では最初の音のオクターブが基準になり、以降省略可
- ドラムのステップシーケンサー記法と音程楽器の記法はclip内で混在しない（kitを使うかどうかで決まる）
- instrumentごとにGate比率（gate_normal / gate_staccato）を設定可能。スタッカート `'` やGate直接指定 `gN` で音符単位の制御もできる
- Gate Off期間が5ms未満の場合は最小5msを確保（gate_normal: 100のレガート時は除く）
- 音程楽器ノートの velocity 既定値は 100。ノートに `vN`（N = 0–127）を付けると Note On の velocity を上書きする。アーティキュレーション / velocity 系修飾子 (`'` / `gN` / `vN`) は順序不同で、各高々 1 回、`'` と `gN` は両立不可。付点 `.` は音価フィールド直後に置く既存仕様を維持する
- アルペジオは `和音:音長 arp(方向:音価)`。和音の音長が全体の長さ、`arp` の音価が1音の長さで、全体が埋まるまで繰り返す（`cm7:4:4 arp(up:32)`）。`random` は同じ高さの音を続けて鳴らさない
- CCオートメーションはステップ方式（1 ステップ = 16 分音符）と時間指定+補間方式（`@小節.拍`、`-` で線形、`-exp` で指数カーブ）
- `var 名前 = 値` で変数定義、`$` なしで参照。変数優先、見つからなければリテラル
- スコープはグローバル（トップレベル）とブロック（`{}` 内）の2段。内側優先
- includeはファイル先頭にのみ記述可能。非includeブロックの後にincludeがあるとエラー
- `device` の `port` 値および `include` のファイルパスは引用符不要。`port` は `}` まで、`include` は行末までを値として読み取る
- includeしたファイルのグローバル変数は呼び出し元にマージ。名前衝突は後勝ち
- 同じファイルの2重includeはサイレントにスキップ
- 拍子はclipごとに指定（省略は4/4）
- スケールはグローバル設定 + clipごとに上書き可能（LSP補完のヒント情報、再生動作には影響しない）
- テンポはグローバル設定 + scene内で変化指定可能
- `pause` / `resume` は引数なしで全体、scene/session 名で全体（一致時）、clip 名で clip 単位を操作。`pause <clip>` は tick を凍結して位相維持、`stop`/`mute` とは独立した操作（§10.4）
- `pause`/`resume` の名前不一致時は no-op + `PausedNoop`/`ResumedNoop` を返す。LSP 診断で事前に Warning 表示
- `mute <clip>` / `unmute <clip>` は clip 専用コマンド。scene/session 名は受け付けない。tick は継続したまま発音だけを制御し、位相を維持する（§10.3.2, §10.4）
- `mute`/`unmute` の名前不一致時は no-op + `MutedNoop`/`UnmutedNoop` を返す。LSP 診断で未定義 clip を Warning 表示
- `stop <clip>` は **削除**（以前の挙動は `mute <clip>` に移行）。`stop <name>` は scene / session 名のみ受理
- 全てのエラーは再生を止めない。通知のみ
