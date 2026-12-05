# 日本語: terms and tone

For whoever translates or reviews the Japanese messages, people and agents
alike. Changes to this list are the maintainer's.

## Tone

- Sentences (descriptions, notices, confirmations) in です・ます, plain
  and short. Avoid piling up 〜してください; prefer a statement of what
  happens (「曲が削除されます。」).
- Buttons and menu items as short nouns or verb stems: 決定, 戻る, 保存,
  削除, 再生.
- Japanese punctuation in Japanese sentences: 。、「」（）. Half-width
  digits and Latin letters.
- A Latin word or name inside Japanese keeps no extra spaces around it
  unless English text follows.

## The privacy note (2026-11-22, an agent's draft for the maintainer's review)

The privacy note (`pages-privacy-*`, and the Japanese half of
`site/privacy.html`) is written in やさしい日本語, the plain Japanese that
public bodies use for residents (出入国在留管理庁・文化庁「在留支援のための
やさしい日本語ガイドライン」, 2020), more plainly than the rest of the UI:

- One idea a sentence, です・ます throughout; aim for 40 characters or
  fewer (a sentence that lists names, services or options may run longer).
- Three or more items as a list (lines starting with "• "), not a chain
  of 、 before a noun; a list item may be a noun phrase.
- Active sentences with the doer named (サーバーは…削除します), not
  passives or causatives, except 退出させる, which is the game's word for
  Kick. No double negatives.
- Common words: 保存する (keep, store), 削除する (delete), 捨てる
  (drop), だれ in kana, コピー (not 複製), 最初の設定 (not 既定). A hard
  word explained once in a sentence of its own: セッション, メモリー,
  User-Agent, 往復時間, リクエスト. A common kanji word stays in kanji
  (案内, 覚える, 防ぐ: the font cut gains them, as for any message).
- The game's terms as above (ルーム, ホスト, 共同ホスト, 管理者, 観客席,
  席, 対戦, 抽選, 準備OK, このデバイス); "sat a stage out" stays ステージに
  参加しなかった here, plainer than 見学.
- Settings' rows named as they read there, in 「」 with their path:
  「設定 → 一般 → 利用統計を送る」.
- No furigana and no spaces between phrases (分かち書き), which some
  やさしい日本語 guidance uses: neither the page nor the game's text has
  ruby, and spaces would read as broken lines in the fold.
- One person speaks (2026-11-27, the maintainer: a solo developer, not
  a company), in the note and in the terms of use (`pages-terms-*`):
  私 where the English says "I" (私は一部の人に鍵を渡しています。,
  私が削除します。), never 私たち, nor 当社 or 運営者, which read as a
  company's; 開発者 in the third person was set aside as stiffer than
  the plain register. The server stays サーバー, the subject of what it does,
  with no possessive. A sentence with no doer in Japanese keeps none.

## Never translated

- The game's name: Dito Dito Infinito (`-game-name`).
- Judgments and grades: they come from the chosen Judge (the ruleset), not
  from the language, and read the same in every language. So do the
  game's readouts: score, percentage, combo, offsets in ms. The one
  exception is DDI's own judgment words, below: English by default, and
  the player may choose Japanese or "Same as game language" instead
  (Settings → Look → Judgment words, `JudgmentWords`);
  its grades (Absolute Dito, Absolute Bot, SSS … D, F) and lamps stay
  Latin.
- The results' marks beside the lamps: REPLAY, AUTOPLAY, ASSIST (with
  the grades, FAILED and QUIT).
- Charts' difficulty names, as StepMania's simfiles name them: Beginner,
  Easy, Medium, Hard, Challenge, Edit.
- Key names as keycaps print them: ENTER, ESC, TAB, SPACE, the arrows.
- BPM; file formats and other games' names (StepMania, .sm, .ssc,
  Dancing☆Onigiri).

## Terms

| English | 日本語 |
| --- | --- |
| song | 曲 |
| chart | 譜面 |
| pack | パック |
| song select | 選曲 |
| difficulty | 難易度 |
| level | レベル |
| play (n.) | プレイ |
| results | リザルト |
| options | オプション |
| speed | スピード |
| autoplay | オートプレイ |
| calibration | キャリブレーション |
| offset | オフセット |
| noteskin | ノートスキン |
| hold | ホールド |
| roll | ロール |
| mine | 地雷 |
| lift | リフト |
| announcer | アナウンサー |
| replay | リプレイ |
| play history | プレイ履歴 |
| import | インポート |
| load / loading | 読み込み / 読み込み中 |
| chart editor | 譜面エディター |
| language | 言語 |
| style (Single, Double…) | スタイル (シングル、ダブル…) |
| lane | レーン |
| Dancing☆Onigiri key mode (5 keys) | 5key |
| mods (as the results list them) | オプション |
| attack (a battle's) | 攻撃 |
| attack power | パワー |
| targeting (whom a full power bar attacks) | ターゲット |
| Spread (an attack policy) | 均等 |
| Retaliate (an attack policy) | 仕返し |
| Top score (an attack policy; `Leader` in code, renamed for people in round DB: "Leader" read as leading the room; since round DC it attacks whoever has the highest score: スコアが最も高い相手) | 最高スコア |

## Terms the screens' drafts settled on (step 3)

Chosen while the screens moved, for one word everywhere; a review may
change any of them, here first.

| English | 日本語 |
| --- | --- |
| receptor | 判定ライン |
| notes (a count) | ノーツ |
| step artist | 譜面作者 |
| bundled songs (the pack) | 収録曲 |
| bundled with the game (a skin, an announcer) | 同梱 |
| snap (4th, 16th…) | スナップ（4分、16分…） |
| measure / beat | 小節 / 拍 |
| start (a song's button) | 開始 |
| retry / restart | リトライ / リスタート |
| interrupted | 中断 |
| unbound | 未設定 |
| binding (a key's, a button's) | 割り当て |
| controller / device / profile | コントローラー / デバイス / プロファイル |
| audio offset / visual offset | 音声オフセット / 表示オフセット |
| guided calibration | ガイド付きキャリブレーション |
| ruleset / gauge | ルールセット / ゲージ |
| timing difficulty (DDI's option and match rule) | タイミング難易度 (its values イージー / ノーマル / ハード; in summaries イージータイミング / ハードタイミング, never 難易度 alone, which is a chart's) |
| turns | ミラー / レフト / ライト / シャッフル |
| appearance | ヒドゥン / サドゥン / ステルス |
| lane cover | レーンカバー（サドゥン+ / ヒドゥン+） |
| reverse / boost / brake / wave | リバース / ブースト / ブレーキ / ウェーブ |
| generated background | 生成背景 |
| field (the lanes) | フィールド |
| reduced motion | 動きを減らす |
| search / suggestions | 検索 / 検索候補 |
| notices | お知らせ |
| share / share list | 共有 / 共有リスト |
| forever (a share's expiry) | 無期限 |
| export | 書き出し |
| token | トークン |
| folder / browser / library | フォルダー / ブラウザー / ライブラリー |
| hide (desktop) / remove (web) | 隠す / 削除 |
| read again | 読み直す |
| video decoder | 動画デコーダー |
| credits / license notice | クレジット / ライセンス表示 |
| an announcer's line | セリフ |
| recording (a take) | 録音 |
| draft (the studio's) | 下書き |
| example | 例 |
| metronome / tap tempo | メトロノーム / タップテンポ |
| waveform / spectrogram | 波形 / スペクトログラム |
| audio view (editor) | 音声ビュー |
| numeric step (controller number editor) | 変更幅 |
| fail delayed | 失敗後も継続 |

## Terms the reports' drafts settled on (step 4)

| English | 日本語 |
| --- | --- |
| simfile | 譜面ファイル |
| warning / skipped / left out / passed over | 警告 / スキップ / 除外 / 無視 |
| Not imported / Imported with problems | 未インポート / インポート済み（問題あり） |
| a skin's element / drawn built in | 要素 / 内蔵の描画 |
| background change / shared background | 背景切り替え / 共有背景 |
| preview video | プレビュー動画 |
| scripted backgrounds | スクリプト背景 |
| the URL importer (DanOni's helper) | インポートツール |
| catalog (its songs) | カタログ |
| a Dancing☆Onigiri work | 作品 |
| recovery | 修復 |
| cache folder / symbolic link | キャッシュフォルダー / シンボリックリンク |
| (a decoder) crashed | 異常終了 |
| a play's input log / record | 入力記録 / 記録 |
| output latency / wired, built-in / wireless / unknown | 出力遅延 / 有線・内蔵 / ワイヤレス / 不明 |
| button / axis / hat (a controller's) | ボタン / 軸 / ハット |
| a pad's face buttons by place | 下ボタン / 右ボタン / 左ボタン / 上ボタン |
| list separator | 、 |

## DDI's judgment words (round 4, an unverified draft)

`judgments.ftl`. Katakana, as the game's judgments read in Japanese
games; Dancing☆Onigiri's words (イイ, シャキン, マターリ) are the
reference for tone where a transliteration reads badly. The hidden
hint carries over: in English every late word has a G; here **every
late word has a voicing mark (゛) and no early word has one**. W0, Miss
and Boo are neither early nor late (アブソリュート and ブー have a ゛ of
their own; nothing hints by them).

| Tier | English early | 日本語 early | English late | 日本語 late |
| --- | --- | --- | --- | --- |
| W0 | Absolute | アブソリュート | (the same) | (the same) |
| W1 | Awesome | オーサム | Amazing | アメージング |
| W2 | Fantastic | ファンタスティック | Glorious | グロリアス |
| W3 | Nice | ナイス | Great | グレート |
| W4 | OK | オーケー | Good | グッド |
| W5 | Too early | ハヤトチリ | Too late | マニアワズ |
| Miss | Miss | ミス | | |
| Boo (and the results' count, Boos) | Boo | ブー | | |
| A hold held to its end (2026-11-13, unverified draft) | Held | キープ | | |
| A hold dropped (2026-11-14, unverified draft) | Dropped | ドロップ | | |

W5 is not transliterated: トゥーアーリー reads badly, and the plain
ハヤスギ / オソスギ would put a ゛ in the early word. ハヤトチリ (早とちり,
jumping the gun) and マニアワズ (間に合わず, did not make it) say it in
the Dancing☆Onigiri spirit and keep the hint. Unsure: whether those two
read naturally as judgments to a native player; オーサム (rare in
Japanese) and アブソリュート (long) might want other words. The hold
outcomes (since 2026-11-13): キープ (kept down to the end) and ドロップ
(dropped; オフ, let off, until English renamed Off to "Dropped" on
2026-11-14), plain game katakana, neither early nor late; the two are one
message each (`judgments-held`, `judgments-dropped`), and a rename of the
English word is followed here. Dancing☆Onigiri's own キター / イクナイ were
the tone's reference but read as net slang.

## Review decisions (2026-11-08, approved by the maintainer)

- Importing adds content to the library: インポート. Loading content already
  present is 読み込み. An action called "Add songs" remains 曲を追加.
- Calibration's full name remains キャリブレーション; the shared short action
  "Calibrate" is 調整 so it fits the footer's buttons.
- Receptors remain 判定ライン: the shared term for the stationary targets in
  every layout, without adopting another game's ステップゾーン terminology.
- Results remain リザルト for a play's screen; generic outcomes can be 結果.
  Speed remains スピード for scrolling; playback rate is 再生速度. Do not
  replace either with ハイスピード, which suggests only speeding up.
- Hiding library entries remains 隠す. macOS app-menu items follow the
  platform's 非表示 (including ほかを非表示); this is an intentional exception.
- Preserve Pump and Techno in style names, as the English source requests.
  Key-hint caps may be separated from their action by a space; this is
  layout, not a space around a Latin word within a Japanese sentence.
- A device whose offset a test measured is 測定済み (Settings' device rows,
  calibration's list), as against 既定値; one not measured is 未測定. The
  action stays 調整 and the start prompt's hint タイミング未調整, which
  sits beside that button.

## The player themselves: 自分, and dropping あなた (2026-11-14)

- A list's own row ("You": the players panel, the Players pop-up, the
  stage's prompt, the Standings) and the badge after the player's own
  signed-in name are 自分, as Japanese game UIs label one's own row;
  あなた addresses someone and reads as a stranger's label there. The
  same for a label of one's own thing (自分の録音).
- Sentences that address the player drop the pronoun where Japanese
  naturally would (このルームのホストです, 選曲を担当しています, 対戦は退出後も
  続きます) rather than translate "you" each time. あなた stays only where
  the sentence needs it to tell the player apart from someone else named
  in it (room-make-host-body: "{ $name }がルームを管理し、あなたは共同ホスト
  になります").

## Terms the multiplayer drafts settled on (round JA, 2026-11-22, an agent's review)

The rooms' messages were drafted over many rounds; this pass chose one word
each where two rounds had two. A native review may change any of them, here
first.

| English | 日本語 |
| --- | --- |
| room / private room | ルーム / プライベートルーム |
| the Battle menu: Quickplay / Public rooms / New room / Join room / CPU practice | クイックプレイ / 公開ルーム / ルームを作る / ルームに参加 / CPU練習 (the maintainer's English names of 2026-12-05; the Japanese a draft) |
| host / co-host / admin | ホスト / 共同ホスト / 管理者 |
| match | 対戦 (never 試合: two rounds wrote both; 対戦 was the older and commoner) |
| battle (the provisional mode, in its note) | バトル |
| stage, stage N | ステージ, ステージ{ $number } (no space, as other Latin digits in Japanese) |
| Ready (the button and the state) / Not ready / Cancel ready | 準備OK / 未準備 / 準備を取り消す |
| pick, choose (the room's songs) / Pick songs / Picks | 選ぶ・選曲 / 選曲する / 選曲 |
| Song choice: Host / Group; the draw | 曲の決め方：ホスト / グループ; 抽選 |
| Repeats: Allowed / Not in a row / Once a match | 繰り返し：可 / 連続は不可 / 対戦中1回まで |
| watch (a stage) / Watch only / watching | 観戦する / 観戦のみ / 観戦中 |
| audience (the room's) / audience link | 観客席 (as a place: open, close, join), 観客 (people) / 観客用リンク |
| sit out (a stage) | 見学 |
| invite link / watch-only link | 招待リンク / 観戦専用リンク |
| place, seat (a player's in a room or match) | 席 (never 枠) |
| Out (life ran out; a label and the rule's value) / to be out | アウト / 脱落する |
| Failed (played on) / left the stage (a forfeit) | 失敗 / 途中退出 |
| life (a play's) | ライフ (never ゲージ where English says life; the gauge itself stays ゲージ) |
| points (a match's), their unit | ポイント, pt (+3pt; 得点 and 点 read as a play's score) |
| Points: Strong / Medium / Mild | 強め / 中くらい / 弱め |
| Charts: As picked / Adaptive | 選んだまま / 適応 (適応譜面 in summaries) |
| shock (an attack's hazard) / power bar | ショック / パワーゲージ |
| Kick / Moderate | 退出させる / 管理モード |
| this device (the phone, tablet or computer the game runs on) | このデバイス (as the privacy note and input devices: one word; 端末, which two rounds wrote, was unified to it) |
| a player's name in a sentence | the name alone, no さん (as the older messages: { $name }がホストになります) |
| You (another person's choice beside one's own, the draw's entries) | 自分 (as the players' rows) |
| Twitch access / connect, disconnect / allow (on Twitch) | Twitchアクセス / 接続、切断 / 許可 |
| ban, timeout, block (Twitch's) / emote / chat | バン、タイムアウト、ブロック / エモート / チャット |

## Terms the two wordings, Options' sections and Find songs settled on (round JA2, 2026-11-28, an agent's review)

The Basic level's plain words (`docs/plans/ui-levels.md`, "Two wordings")
and the newer areas chose these; a native review may change any of them,
here first.

| English | 日本語 |
| --- | --- |
| Show advanced settings / advanced settings | 上級設定を表示 / 上級設定 |
| a section of Settings (as the Tab hint names it) | 分類 |
| default (Settings' values) | 既定値 (最初の設定 stays the privacy note's plainer word only) |
| the targets (Basic's word for receptors) | 合わせる位置 (the Advanced wording keeps 判定ライン) |
| long notes (Basic's word for holds) | 長押し |
| stray presses (Basic's word for Boos) / Boos on | 空打ち / Booあり |
| the delays (Basic's word for offsets) / sound, picture | 遅れ / 音、映像 |
| the radar's plain spokes: runs / pairs / threes / repeats / chord repeats / tricky | 連続 / 2つ押し / 3つ押し / 連打 / 同時連打 / 複雑さ (連打 is plain Japanese for hitting the same thing again and again, so it names the repeats, a jack's plain word; a run of different notes is 連続) |
| the radar's Advanced spokes: Stream / Jumps / Hands / Jacks / Chordjacks / Tech | ストリーム / ジャンプ / ハンド / 縦連 / 同時縦連 / テクニカル (縦連 is the Japanese players' word for a jack) |
| a song source (This computer, a plugin) / Find songs | ソース (曲のソース where it stands alone) / 曲を探す |
| This computer (the built-in source) | このコンピューター |
| Played before / Fetched this session | 前にプレイした曲 / 今回取得した曲 |
| Kick, explained in the privacy note and the terms of use | メンバーをルームから外す, then ゲームでは、これを「退出させる」と呼びます (as the English names the button) |

## Settings and the modes' names (rounds ST1 and ST1b, 2026-12-01): drafts

An agent's drafts, not yet reviewed by a person; a review may change any
of them, here first. "Options" (オプション) stays for what a player
chooses for one play on the start prompt (and the results' mods); the
screen of lasting choices is 設定.

| English | 日本語 |
| --- | --- |
| Settings (the screen; the Mac's menu item Settings…) | 設定 (設定…) |
| its sections: Gameplay / Look / Sound / Controls / Songs / Battle / General | ゲームプレイ / 見た目 / サウンド / 操作 / 曲 / バトル / 一般 |
| From other sections (a section's group of rows whose home is another) | ほかの分類から |
| In General (a second place's card: its home) | 一般の設定 (「{ $section }の設定」) |
| Layout (the Preview's key hint: the layout it shows) | レイアウト |
| Find a setting… | 設定を検索… |
| Battle (the mode played with others: the start menu's choice, its home) | バトル |
| Freeplay (the mode played alone: the start menu's choice) | フリープレイ |


## Terms the Settings drafts settled on (round JR, 2026-12-01, an agent's review)

Settled by an agent's review pass over the Settings rounds' drafts, not by
a person; a native review may change any of them, here first.

| English | 日本語 |
| --- | --- |
| a Settings path in a running sentence / in parentheses | 「設定 → バトル → ホストするとき」 in 「」 (as the privacy note) / (設定 → 一般) without |
| You (This room's group: the player's own part) | 自分 (as the players' rows; あなた stays only where another subject would take 自分 for itself: a plugin "runs with your access", あなたと同じ権限で) |
| the room's hosts (host and co-hosts) / the room's host (its owner) | ホストと共同ホスト / ホスト |
| Before a song (Songs' group) | 曲を始める前 |
| failed (a play, the Fail rule, Dancing☆Onigiri's gauges) | 失敗 (never クリア失敗, as the Fail row's description) |
| stray presses (Basic's Boos, Dancing☆Onigiri's Excessive) | 空打ち (never 空押し) |
| timing windows | 判定幅 (never 判定枠) |
| ticked holds | ティック式 |
| a full power bar | パワーゲージが満タン |
| receptors in a skin's own words (Receptor snap, Receptor interior) | 判定ライン (never レセプター) |
| 5 keys (a side's line) | 5key, as the glossary's key mode |
| background changes (Random movies' side) | 背景の切り替え |
| ban (Twitch's) in a sentence | バン (never BAN) |
| a plugin switched on / off (the notices) | オンにしました / オフにしました (the question and the lead keep 有効にする) |
| a visual offset's dial | 曲の時刻を{ $ms }ミリ秒進めた（戻した）位置に矢印を描きます, as the row's description |
| a unit in a sentence | ミリ秒 (the number forms keep ms) |
