## Options.

options-language = 言語（Language）

options-language-system = システムに合わせる（{ $language }）

options-language-description = メニューの言語です。スコアや評価はどの言語でも同じです。判定の言葉は、変更しない限り英語です。
options-show-advanced = 上級設定を表示
options-show-advanced-description = オンにすると、リズムゲームに慣れた人向けのものも含め、すべての設定を表示します。オフでは、多くのプレイヤーに必要なものだけを表示します。表示しないものも有効なままで、変更した数を各分類の最後に表示します。
options-more-show-advanced = 上級設定を表示
options-more-hide-advanced = 上級設定を非表示
options-advanced-changed = 上級の変更：{ $count }件
options-advanced-changed-reset = 元に戻す
options-advanced-changed-show = 表示
options-advanced-changed-description = { $count ->
   *[other] この分類の上級設定のうち、{ $count }件を既定値から変更しています。変更は今も有効です。「表示」を押すと上級設定を表示し、「元に戻す」を押すと既定値に戻します。
}

## The screen.

options-header = 設定
options-title = 設定
options-saved = 変更はすぐに保存されます
options-hint-option = 項目
options-hint-change = 変更
options-hint-preview = プレビュー
options-hint-layout = レイアウト
options-card-home = { $section }の設定
options-hint-section = 分類
options-more-title = 設定
options-more-preview-layout = プレビューのスタイルを変更
options-preview-layout = プレビュー：{ $style }
options-preview-reverse = リバース
options-preview-standing-hand = 手の立ちポーズ
options-preview-caption = 手の立ちポーズ · 配置のプレビュー
options-speed-value = ×{ $speed }
options-percent = { $percent }%
options-ms = { $ms } ms
options-px = { $px } px
options-seconds = { $seconds }秒
options-db = { $db } dB
options-muted = ミュート

## Sections.

options-section-gameplay = ゲームプレイ
options-about-gameplay = スピード、ノーツをやさしくする設定、タイミングの厳しさ
options-section-look = 見た目
options-about-look = 矢印、プレイ中に表示するもの、背景、踊る手
options-section-sound = サウンド
options-about-sound = 音量、ゲームの音、アナウンサー、音楽とのタイミング合わせ
options-section-controls = 操作
options-about-controls = キーボード、タッチスクリーン、コントローラー
options-section-songs = 曲
options-about-songs = { $platform ->
    [web] 曲が始まる前のカウントダウン、追加する譜面
   *[desktop] 曲が始まる前のカウントダウン、追加する譜面、曲の入手元
}
options-section-multiplayer = バトル
options-about-multiplayer = ステージ中の表示、ルームの曲、Twitchチャット、ホストするときのルール
options-section-room = このルーム
options-about-room = ルームのルールと設定、自分の参加のしかた
options-section-general = 一般
options-about-general = 言語、メニュー、データとプライバシー、トラブルシューティング

## Groups.

options-group-speed = スピードと向き
options-group-easier = やさしくする
options-group-twists = アレンジ
options-group-strict = 判定の厳しさ
options-group-rulesets = ほかのルールセット
options-group-song-end = 曲の終わり
options-group-danoni = Dancing☆Onigiriのルール
options-group-arrows = 矢印
options-group-field = フィールドの表示
options-group-background = 背景
options-group-hand = 踊る手
options-group-volume = 音量
options-group-game-sounds = ゲームの音
options-group-announcer = アナウンサー
options-group-in-time = 音楽とのタイミング
options-group-known-devices = 記録済みのデバイス
options-group-keyboard = キーボード
options-group-touch = タッチスクリーン
options-group-controllers = コントローラー
options-group-before-song = 曲を始める前
options-group-more-charts = 追加する譜面
options-group-song-sources = 曲の入手元
options-group-stage = ステージ中
options-group-room-songs = ルームの曲
options-group-twitch-chat = Twitchチャット
options-group-level-language = 上級設定と言語
options-group-menus = メニュー
options-group-your-data = データ
options-group-online-privacy = オンラインとプライバシー
options-group-troubleshooting = トラブルシューティング
options-group-also = ほかの分類から
options-group-match-rules = 対戦のルール
options-group-room-settings = ルームの設定
options-group-you = 自分
options-group-host-rules = ホストするとき：対戦のルール
options-group-host-room = ホストするとき：ルームの設定
options-group-host-keep = ホストするとき

## Settings' home.

options-home-changed = { $count ->
   *[other] { $count }件変更
}
options-home-hidden-changed = { $count ->
   *[other] 表示していない設定のうち{ $count }件を変更
}
options-find-placeholder = 設定を検索…
options-find-none = その名前の設定はありません。
options-find-advanced = 上級
options-find-where = { $section } · { $group }
options-hint-open = 開く
options-hint-find = 検索

## Scroll.

options-speed = スピード
options-speed-description = 矢印が動く速さです。速くすると矢印どうしの間が広がり、ノーツの多い曲が見やすくなることがあります。
    .advanced = 矢印がスクロールする速さです。譜面のテンポにこの倍率を掛けます。
options-speed-source = 譜面独自のスピード
options-speed-source-mine = 自分の設定
options-speed-source-chart = 譜面の設定
options-speed-source-description = 独自のスクロールスピードを持つ譜面があります（Dancing☆Onigiriの作品）。上のスピードで遊ぶか、譜面のスピードで遊ぶかを選びます。
options-reverse = リバース
options-reverse-description = 矢印が下へ動き、合わせる位置が画面の下になります。
    .advanced = 矢印が下へスクロールし、判定ラインが画面の下になります。
options-scroll-action = スクロール変化
options-scroll-action-normal = 通常
options-scroll-action-boost = ブースト
options-scroll-action-brake = ブレーキ
options-scroll-action-wave = ウェーブ
options-scroll-action-description = ブーストは判定ラインの近くで矢印が加速し、ブレーキは減速します。ウェーブはスクロール速度が周期的に変わります。

## Notes.

options-turn = ターン
options-turn-mirror = ミラー
options-turn-left = レフト
options-turn-right = ライト
options-turn-shuffle = シャッフル
options-turn-description = 矢印のレーンを入れ替え、譜面全体に同じ配置を使います。シャッフルはプレイごとに新しい並びになります。
options-appearance = 見え方
options-appearance-normal = 通常
options-appearance-hidden = ヒドゥン
options-appearance-sudden = サドゥン
options-appearance-both = 両方
options-appearance-stealth = ステルス
options-appearance-description = ヒドゥン：ノーツが判定ラインの手前で消えます。サドゥン：ノーツが遅れて現れます。ステルス：ノーツがまったく見えません。
options-lane-cover = レーンカバー
options-lane-cover-sudden = サドゥン+
options-lane-cover-hidden = ヒドゥン+
options-lane-cover-both = 両方
options-lane-cover-description-keys = レーンを覆うパネルです。サドゥン+はノーツが来る側を、ヒドゥン+はノーツが向かう側を覆います。プレイ中はPage UpとPage Downで動かし、Enterで表示を切り替えます。
options-lane-cover-description-pad = レーンを覆うパネルです。サドゥン+はノーツが来る側を、ヒドゥン+はノーツが向かう側を覆います。プレイ中は{ $start }を押しながら上か下のレーンに割り当てたボタンを押すと動きます。{ $start }を短く押すと表示を切り替えます。
options-lane-cover-description-unbound = レーンを覆うパネルです。サドゥン+はノーツが来る側を、ヒドゥン+はノーツが向かう側を覆います。プレイ中に動かしたり切り替えたりするには、コントローラーのStartの割り当てが必要です。
options-cover-sudden-height = サドゥン+の高さ
options-cover-sudden-description = サドゥン+がレーンを覆う量です。プレイ中に変えた高さはそのまま残ります。
options-cover-hidden-height = ヒドゥン+の高さ
options-cover-hidden-description = ヒドゥン+がレーンを覆う量です。プレイ中に変えた高さはそのまま残ります。
options-cut = ノーツを減らす
    .advanced = ノーツ
options-cut-all = オフ
    .advanced = すべて
options-cut-quarters = 拍のみ
    .advanced = 4分のみ
options-cut-eighths = 拍と半拍
    .advanced = 8分まで
options-cut-description = 速いノーツを省きます。「拍のみ」は拍の上のノーツだけを残し、「拍と半拍」はその間のノーツも残します。こうしたプレイはリザルトでASSISTと表示され、ベストも別に記録されます。
    .advanced = 細かい拍のノーツを省きます。簡略化したプレイはリザルトでASSISTと表示されます。
options-simplify-onigiri = おにぎりなし
options-simplify-onigiri-description = おにぎりのノーツを除いたDanOniの譜面を、シングル、ソロ、ダブル、Techno 8パネルに別に追加します。アシスト扱いになるのはこれらの版だけで、元の譜面もそのまま遊べます。
options-simplify-center = 中央なし
options-simplify-center-missing = 譜面がない難易度
options-simplify-center-all = すべて
options-simplify-center-description = 中央のノーツを除いたPumpの譜面を、各パッドを時計回りに45度回転させて、シングルとダブルに追加します（ASSIST表示）。「譜面がない難易度」では、変換先のスタイルにその難易度の譜面がない場合だけ追加します。
options-at-once = 同時押しを制限
    .advanced = 同時押し
options-at-once-any = オフ
    .advanced = 制限なし
options-at-once-two = 2つまで許可
    .advanced = 2つまで
options-at-once-one = 同時押しなし
    .advanced = 1つ
options-at-once-description = 同時押しは、2つ以上のノーツを同時に押すことです。「2つまで許可」は2つの同時押しを残し、それより多いノーツは省きます。「同時押しなし」では、ノーツは1つずつになります。こうしたプレイはリザルトでASSISTと表示され、ベストも別に記録されます。
    .advanced = 同時に押すパネルの最大数です（ホールドを含む）。「2つまで」は2つの同時押しを残し、手やキーボード向けの矢印を省きます。「1つ」は同時押しも省きます。左の矢印から先に省かれます。
options-no-stretch = 開脚なし
options-no-stretch-description = ダブル、Pumpのハーフダブル/ダブル、DanOni 9Aで、大きく開く組み合わせを省きます。既存のホールドは残り、新しい左側のノーツから先に省かれます。プレイはアシスト扱いになります。
options-no-holds = 長押しなし
    .advanced = ホールドなし
options-no-holds-description = 押し続けるノーツが、1回押すだけのノーツになります。こうしたプレイはリザルトでASSISTと表示され、ベストも別に記録されます。
    .advanced = ホールドとロールは単発のノーツになります。
options-convert-pump-single = Pumpを5keyで
options-convert-pump-single-description = Pumpシングルの譜面を5keyに追加します。中央はおにぎりに対応し、四隅は時計回りに45度回転します。変換した譜面として表示され、元の譜面のルールで判定されます。
options-convert-five-keys = 5keyをPumpで
options-convert-five-keys-description = DanOniの5key譜面をPumpシングルに追加します。おにぎりは中央に対応し、矢印は四隅に回転して配置されます。変換した譜面として表示され、元の譜面のルールで判定されます。

## Rules.

options-ruleset-mode = 譜面ごとのルール
options-ruleset-mode-ruleset = 下のルールセット
options-ruleset-mode-game = 譜面のゲーム
options-ruleset-mode-danoni = Dancing☆Onigiri
options-ruleset-mode-description = すべての譜面に下のルールセットを使うか、各譜面が作られたゲームのルールを使うか（Dancing☆Onigiriの作品とFFRのレベルはそれぞれのルール、その他は下のルールセット）、すべての譜面にDancing☆Onigiriのルールを使うかを選びます。
options-ruleset = ルールセット
options-ruleset-approximate = { $ruleset }（近似）
options-ruleset-description = タイミングの判定とスコアの計算方法です。このゲーム独自のDDI、または名前を挙げたゲームのルールを使います。
options-ddi-difficulty = タイミング難易度
options-ddi-easy = イージー
options-ddi-normal = ノーマル
options-ddi-hard = ハード
options-ddi-difficulty-description = イージーは早押しや遅押しの許される幅が広くなり、ミスで減るライフが5分の1になります。ハードは幅が狭くなり、減るライフが2倍になります。ベストはタイミング難易度ごとに別々に記録されます。
    .advanced = イージーはすべての判定幅が広くなり、ミスで減るライフが5分の1になります。ハードは判定幅が狭くなり、減るライフが2倍になります。ベストはタイミング難易度ごとに別々に記録されます。
options-ddi-boos = Boo
options-ddi-boos-description = オンにすると、ノーツのないところを押すとBooになります。ライフとスコアが減り、フルコンボのランプも取れなくなります。地雷から離れるとき、リフトの準備中、ロックされたレーン、譜面の長い休みの間はBooになりません。Booがオンのときのベストは別に記録されます。
options-ddi-practice = 練習
options-ddi-practice-description = オンにすると、ライフが空になってもプレイは終わりません。ライフが0のまま最後まで続き、失敗として記録されます。
options-ddi-score = スコア表示
options-ddi-score-score = スコア
options-ddi-score-percent = パーセント
options-ddi-score-description = プレイ中と選曲でのスコアの表示です。譜面が長いほど高くなるスコアか、パーセントを選びます。リザルトには両方が表示されます。
options-ddi-words = 判定の言葉
options-ddi-words-game = ゲームの言語に合わせる
options-ddi-words-description = プレイ中の判定の言葉を、英語、ほかの言語、またはメニューの言語で表示します。変わるのは言葉だけで、判定は変わりません。
options-rejudge = 記録済みのプレイ
options-rejudge-button = 判定し直す
options-rejudge-description = 記録済みのすべてのプレイを、今選んでいるルールで入力記録から判定し直し、そのスコアをここのベストに反映します。プレイしたときの結果も残ります。判定し直したプレイは、プレイ中にこのルール（地雷によるレーンのロックやBoo）に合わせて動いていたわけではありません。
options-holds = ホールド
options-holds-by-game = ゲームどおり
options-holds-dance = ダンス
options-holds-ticked = ティック
options-holds-description = ティック式のホールドは押している間一定の間隔で判定され、そのたびにコンボとスコアが加算されます。ダンス式のホールドは終わりに1回だけ判定されます。ゲームどおり：Pumpの譜面ではティック式です。Dancing☆Onigiriの譜面は独自の方式のままです。
options-fail = 失敗
options-fail-immediate = 即時
options-fail-delayed = 失敗後も継続
options-fail-at-end = 終了時
options-fail-description = ライフが空になったときの失敗の扱いです。即時に曲を終える、即時に失敗するが最後まで続ける、終了時にまだ空なら失敗、失敗なし、から選びます。リザルトにはライフが空になった時点が表示されます。FFRのルールでは常に即時です。

options-song-ending = 曲の終わり方
options-song-ending-after-last-note = 最後のノーツのあと
options-song-ending-music-ends = 音楽が終わったとき
options-song-ending-description = プレイが終わってリザルトを開くタイミングです。最後のノーツのすぐあとか、音楽が最後まで流れたあとかを選びます。後者では、最後のノーツのあとにEnterまたはStartでリザルトへ進めます。バトルは常に最後のノーツのあとに終わります。

options-song-end-fade = フェードアウト
options-song-end-fade-description = 最後のノーツのあと、この時間をかけて音楽が消えていき、その1秒後にリザルトを開きます。オフでは最後のノーツのすぐあとに終わり、音楽はリザルトの間も流れ続けます。
options-life-difficulty = ライフ難易度
options-life-difficulty-description = 高いほどライフの減少量が増え、回復量が減ります（StepManiaの段階で、4がルールセット本来の値です）。DDR AのゲージとFFRのライフは独自の設定を使います。
options-judge-difficulty = 判定難易度
options-judge-difficulty-description = 高いほどすべての判定幅が狭くなります（StepManiaの段階で、4がルールセット本来の値、Justiceが最も狭い設定です）。自己ベストは段階ごとに別に記録されます。FFRのルールでは独自の判定幅を使います。
options-life-type = ライフ
options-life-type-bar = バー
options-life-type-battery = バッテリー
options-life-type-description = ルールセットのライフバーか、ライフを数で持つバッテリーかを選びます。バッテリーは、Greatより悪い判定、踏んだ地雷、離したホールドのたびに1つ減ります。FFRのルールでは使えません。
options-lives = バッテリーのライフ数
options-lives-description = バッテリーの最初のライフの数です。
options-ddr-gauge = DDRゲージ
options-ddr-gauge-normal = ノーマル
options-ddr-gauge-description = DDR Aのゲージです。LIFE4はライフ4つ、RISKYは1つです。FLAREは回復せず、レベルがランクとして残ります。FLOATING FLAREは空になるたびにレベルが1つ下がります。
options-danoni-gauge = ゲージ
options-danoni-gauge-first = 譜面の先頭ゲージ
options-danoni-gauge-border = { $gauge }（ボーダー）
options-danoni-gauge-description = Dancing☆Onigiriのルールで遊ぶ譜面に使います。譜面が独自のゲージを用意していることもあります。選んだゲージがない場合は、その譜面の先頭のゲージを使います。
options-danoni-range = 判定範囲
options-danoni-range-description = Dancing☆Onigiriのルールでの判定幅の広さです。
options-danoni-excessive = Excessive
options-danoni-excessive-chart = 譜面どおり
options-danoni-excessive-description = 早すぎる空打ちでライフが減ります。

## Timing.

options-calibration = キャリブレーション
options-calibration-description = 音や矢印に合わせて操作し、このデバイスの音と映像の遅れを測ります。押したタイミングが意図どおりに判定されるようになります。
    .advanced = 音や矢印に合わせて操作し、音声と表示のオフセットを測ります。
options-audio-offset = 音声オフセットの既定値
options-audio-offset-description = プロファイルのない音声出力に使います。正の値：時計より遅れて音楽が聞こえます（Bluetoothでよくあります）。
options-visual-offset = 表示オフセットの既定値
options-visual-offset-description = プロファイルのないディスプレイに使います。正の値では、曲の時刻を少し先に進めた位置に矢印を表示します。
options-audio-offset-in-use = 使用中（新しい出力先）
options-visual-offset-in-use = 使用中（新しいディスプレイ）
options-sound-output = 音声の出力先
options-sound-output-description = ゲームの音を鳴らす出力先です。システムが使っている出力先にするか、いつも自分で選んだ出力先にするかを選べます。選んだ出力先が未接続の間はシステムの出力先で鳴り、つながると曲の合間に元へ戻ります。
options-sound-output-default = システムの既定
options-sound-output-missing = 未接続
options-sound-output-numbered = { $name }（{ $number }）
options-profile-audio = 音声：{ $device }
options-profile-display = 表示：{ $device }
options-profile-calibrated = 測定済み
options-profile-default = 既定値
options-profile-in-use = 使用中 · { $kept }
options-profile-used-last = 前回使用 · { $kept }
options-profile-description = オフセットは音声の経路とディスプレイごとに保存され、曲の開始時に合うものが選ばれます。
options-profile-forget = 削除
options-profile-forget-description = このデバイスの登録とオフセットを削除します。次に使うときは既定値でプレイし、キャリブレーションを勧めます。
options-offset-forget-audio-description = 登録済みの音声出力 { $count } 件とそのオフセットを削除します。次に使うときはこの既定値でプレイし、キャリブレーションを勧めます。
options-offset-forget-display-description = 登録済みのディスプレイ { $count } 件とそのオフセットを削除します。次に使うときはこの既定値でプレイし、キャリブレーションを勧めます。

## Sound.

options-volume = 音量
options-volume-description = ゲームの音全体（音楽、効果音、アナウンサー）の音量です（設定を同じ幅で変えると、聞こえる音量の変化もほぼ同じになります）。
options-sample = 試聴
options-sample-play = 試聴する
options-sample-stop = 停止
options-sample-description = この音量で曲のプレビューを再生します。
options-assist-clap = ノーツごとに手拍子
    .advanced = アシストクラップ
options-assist-clap-description = ノーツのタイミングちょうどに手拍子が鳴り、押すタイミングが音でわかります。
    .advanced = ノーツが来るたびに、拍ぴったりに手拍子を鳴らします。ステップの位置を耳で確かめられます。
options-mine-sound = 地雷の音
options-mine-sound-description = 地雷やショックアローを踏んだときに音が鳴ります。
options-announcer = アナウンサー
options-announcer-description = { $platform ->
    [web] プレイにコメントし、評価を読み上げる声です。ゲームに付属のものか、「曲を追加」でインポートしたアナウンサーパック（StepManiaやその派生のもの）を選べます。
   *[desktop] プレイにコメントし、評価を読み上げる声です。ゲームに付属のものか、曲フォルダーのAnnouncersフォルダーにあるアナウンサーパック（StepManiaやその派生のもの）を選べます。
}
options-announcer-description-silent = アナウンサーが話す声です。「アナウンサーのセリフ」が「なし」の間は話しません。そこで別の設定を選ぶと、ここで選んだ声が話します。
options-announcer-lines = アナウンサーのセリフ
options-announcer-lines-description = プレイ中にアナウンサーが話す量です。「なし」にするとどこでも話さなくなり、選んだ声はそのまま残ります。
options-announcer-lines-none = なし
options-announcer-lines-sparse = 少なめ
options-announcer-lines-normal = ノーマル
options-announcer-lines-noisy = 多め
options-announcer-language = 言語
options-announcer-language-game = ゲームの言語に合わせる（{ $language }）
options-announcer-language-mixed = ミックス
options-announcer-language-description = アナウンサーが話す言語です。標準ではゲームの言語に合わせますが、その言語のひとつや、すべての言語のミックスも選べます。
options-announcer-script-stopped = スクリプトが停止しました
options-announcer-tag-description = パックがこの名前で印を付けたセリフを、アナウンサーが話すかどうかです。
options-takes-on = すべてのテイクを話します。
options-takes-off = 「{ $tag }」の印が付いたテイクは話しません。
options-announcer-volume = アナウンサーの音量
options-announcer-volume-description = アナウンサーの声の大きさで、音量に対する割合です（音量をミュートするとこちらもミュートされます）。
options-announcer-remove = このアナウンサー
options-announcer-remove-button = 削除
options-announcer-remove-description = { $platform ->
    [web] インポートしたアナウンサーをこのブラウザーから削除します。
   *[desktop] アナウンサースタジオで作ったアナウンサーを削除します。
}
options-announcer-studio = 自分のアナウンサー
options-announcer-studio-button = 作る…
options-announcer-studio-description = アナウンサースタジオを開きます。自分の声の録音を持ち込み、各セリフをゲームで使われる場面で聞いて、ここで使ったり共有したりできます。

## Display.

options-field-place = フィールドの位置
options-field-place-center = 中央
options-field-place-left = 左
options-field-place-right = 右
options-field-place-near-left = やや左
options-field-place-near-right = やや右
options-field-place-description = レーンを画面のどこに置くかです。画面の中央か、左半分または右半分の中央です。
options-show-deltas = タイミング誤差の表示
options-show-deltas-description = 各判定が何ミリ秒早かったか遅かったかを表示します。
options-dancing-hand = 踊る手
options-dancing-hand-description = シングル、ソロ、Pumpシングル、Techno 8パネル、5key、7key、9Bkeyの譜面に合わせて手が踊ります（おにぎりは中央のタイル）。同時押しはホールドを含めて最大2つです。
options-dancing-hand-multiplayer = バトルでの踊る手
options-dancing-hand-multiplayer-description = バトルのステージでも、自分のフィールドの後ろで手が踊るかどうかです。オフにすると、ほかのプレイヤーのフィールドを表示しているあいだ、手を準備する処理を省けます。
options-opponent-fields = 対戦相手のフィールド
options-opponent-fields-all = 入るだけ
options-opponent-fields-eight = 8人まで
options-opponent-fields-description = バトルのステージで、画面に入るだけの対戦相手それぞれに小さなフィールドを表示するか、最大8人（自分を攻撃している人、自分が攻撃した人、順位の近いライバル）にするかを選びます。大人数のルームでは「8人まで」のほうがコンピューターの負担が軽くなります。

options-stage-results = ステージの結果
options-stage-results-split = 分ける
options-stage-results-combined = まとめる
options-stage-results-description = バトルのステージの後、全員のプレイと対戦の順位を、「ステージ」と「順位」の2つのタブに分けて表示するか、1つの表にまとめて表示するかを選びます。
options-twitch-chat = ルームでのTwitchチャット
options-twitch-chat-emotes = エモート
options-twitch-chat-messages = エモートとメッセージ
options-twitch-chat-description = ホストがTwitchチャットを表示しているオンラインルームで、プレイ中にフィールドの後ろをチャットが流れます。フリープレイでは表示されません。チャットを読むにはTwitchでの許可が必要で、サインイン中にオンにすると求められます。Twitchとの接続は「設定 → 一般」で切断できます。
options-twitch-chat-no-access = Twitchアクセスがチャットの読み取りを許可していないため、チャットは表示されません。一度オフにしてからオンにすると、Twitchで許可できます。
options-chat-style = チャットの表示
options-chat-style-across = 横に流れる
options-chat-style-across-from-left = 左から右へ流れる
options-chat-style-falling = 縦に落ちる
options-chat-style-rising = 下から昇る
options-chat-style-description = 横に流れる：チャットが画面全体を右から左へ流れます。左から右へ流れる：その逆向きです。縦に落ちる：画面全体を上から落ちます。下から昇る：画面の下から上へ昇ります。どれも、自分のフィールド、対戦相手のフィールド、スコアの後ろを動きます。
options-chat-names = 発言者の名前
options-chat-names-description = チャットの各メッセージの先頭に、書いた人の名前を表示します。
options-chat-emotes-from = エモートの取得元
options-chat-emotes-from-twitch = Twitch
options-chat-emotes-from-others = Twitchとその他
options-chat-emotes-from-description = Twitchのエモートだけか、チャンネルの7TV・BetterTTV・FrankerFaceZのエモートも表示するか。画像はそれぞれの保存先から取得され、取得先にはこのデバイスのアドレスが伝わります。
options-chat-opacity = チャットの不透明度
options-chat-opacity-description = フィールドの後ろでチャットがどれだけはっきり見えるか。レーンの中では、背景と同じようにフィールドフィルターで暗くなります。
options-room-ahead = ルームの曲の先読み
options-room-ahead-everything = すべて
options-room-ahead-likely = 次に遊びそうな曲
options-room-ahead-off = オフ
options-room-ahead-description = オンラインルームで、曲が選ばれる前にルームの曲を用意し、ステージをすぐに始められるようにします。すべて（動画は除く）、次に遊びそうな8曲（128 MBまで）、またはなし。ルームを出ると削除されます。このデバイスの既定：{ $device }。
options-hand-layout = フィールドと手の配置
options-hand-layout-follow = フィールドに従う
options-hand-layout-right-left = フィールド右／手左
options-hand-layout-left-right = フィールド左／手右
options-hand-layout-center-right = フィールド中央／手右
options-hand-layout-center-left = フィールド中央／手左
options-hand-layout-near-right-left = フィールドやや右／手やや左
options-hand-layout-near-left-right = フィールドやや左／手やや右
options-hand-layout-description = 2つの表示をまとめて配置します。フィールドの位置を変えると「フィールドに従う」に戻ります。プレビューでは手が基準の立ちポーズで表示されます。
options-hand-frame-width = 手の枠の幅
options-hand-frame-width-description = 手のカメラ枠の幅で、画面に対する割合です。ノーツの帯の後ろまで広がることがあります。
options-hand-frame-height = 手の枠の高さ
options-hand-frame-height-description = 手のカメラ枠の高さです。下端に少し余白をとって揃えます。
options-ghost = ベストと比べる
    .advanced = ベストのゴースト
options-ghost-description = スコアの下に、その譜面の自己ベストをどれだけ上回っているか、または下回っているかを表示します。
options-receptor-snap = 判定ラインに吸着
options-receptor-snap-description = ノーツが判定ラインに最も近づくフレームで、ぴったり重なるように表示します。
options-lyrics = 歌詞
options-lyrics-description = 歌詞のある曲で歌詞を表示します（Dancing☆Onigiriの作品、歌詞ファイルのある曲）。
options-bg-brightness = 背景の明るさ
options-bg-brightness-description = 矢印の後ろの曲の背景の明るさです。オフでは何も表示しません。
    .advanced = フィールドの後ろの曲の背景の明るさです。オフでは何も表示しません。
options-video = 背景動画
options-video-auto = 自動
options-video-description = 曲によっては、矢印の後ろで動画が流れます。「自動」では、動画でゲームの動きが重くなると、その曲の残りは動画を止めます。遅いデバイスでは、「オフ」がいちばん軽くなります。
    .advanced = 音楽に合わせてフィールドの後ろで動画を再生します。自動では、動画でフレームが落ちるとその曲の残りは止めます。オフではデコーダーを読み込みません。
options-random-movies = ランダムムービー
options-random-movies-description = 背景切り替えのない曲で、RandomMoviesフォルダーの動画を4小節ごとに替えながら再生します（StepManiaと同じ方式です）。
options-generated-background = 生成背景
options-generated-background-sky = 夕暮れの空
options-generated-background-bars = スペクトラムバー
options-generated-background-kaleidoscope = 万華鏡
options-generated-background-field = フィールドと線
options-generated-background-rain = 輪郭の雨
options-generated-background-description = 曲の背景がないとき、代わりに表示します。穏やかな夕暮れの空か、音楽から描く絵を選べます（Dancing☆Onigiriの作品はレイヤーが背景なので除きます）。
options-generated-over-pictures = 曲の背景の上にも
options-generated-over-pictures-description = 曲自身の背景画像の上にも、音楽から描く絵を重ねます（万華鏡は画像を折り込みます）。夕暮れの空は曲の画像を覆いません。
options-generated-palette = 生成背景の色
options-generated-palette-ink = インク
options-generated-palette-dusk = 夕暮れ
options-generated-palette-moss = 苔
options-generated-palette-ember = 残り火
options-generated-palette-mono = モノクロ
options-generated-palette-description = 音楽から描く絵の配色です（夕暮れの空は自分の色のままです）。
options-background-frame = 背景の枠
options-background-frame-auto = 自動
options-background-frame-screen = 画面全体
options-background-frame-description = 背景と動画を表示する枠の形です。元の画面の縦横比に合わせられます（自動では曲の動画、なければ背景に合わせます）。周囲の余白には、ぼかした背景を表示します。
options-field-filter = 矢印の後ろを暗く
    .advanced = フィールドフィルター
options-field-filter-description = 矢印の後ろの曲の背景を暗くして、矢印を見やすくします。
    .advanced = レーンの後ろの曲の背景を暗くします。
options-reduced-motion = 動きを減らす
options-reduced-motion-system = システムに合わせる
options-reduced-motion-system-now-on = システムに合わせる（今はオン）
options-reduced-motion-system-now-off = システムに合わせる（今はオフ）
options-reduced-motion-system-unknown = システムに合わせる（ここでは分からないのでオフ）
options-reduced-motion-description = メニューのスライドをなくし、アートの動きを止めます。
options-cursor = カーソル
options-cursor-pointer = Infinitoのカーソル
options-cursor-infinito = Infinitoの矢印
options-cursor-system = システム
options-cursor-description = アニメーションするInfinitoのアートか、システムのカーソルです。テキストやドラッグのカーソルはシステムの形のままです。
options-cursor-size = カーソルの大きさ
options-cursor-size-description = アートの大きさ（論理ピクセル）です。システムのカーソルはシステムの大きさになります。
options-start-countdown = 開始のカウントダウン
options-start-countdown-description = 選曲で選んだ曲は、この時間がたつと自動で始まります。Enter（またはStart）ですぐに開始し、ほかのキーやタップで自動開始を待機させます。
options-chart-ratings = 譜面の難易度
options-chart-ratings-from-song = 曲の表記
options-chart-ratings-msd = MSD
options-chart-ratings-estimate = DDI推定
options-chart-ratings-description = MSDは4レーンの譜面のパターンをキーボード向けに評価します（Etternaの計算方式による）。DDI推定は私が独自に作った試験的なもので、シングルの譜面だけが対象です。どちらもバックグラウンドで計算し、値のない譜面は曲の数値を薄く表示します。
options-skill-radar = スキルレーダー
options-skill-radar-description = 横長の画面では、選曲画面の譜面の一覧がボタンの一列になり、選んだ譜面のスキルを数値つきのレーダーで表示します。MSDのもの、または譜面の難易度がDDI推定のときはその推定のものです。
options-graphics = グラフィックス
options-graphics-auto = 自動
options-graphics-webgl2 = WebGL2
options-graphics-description = 自動：使える環境ではWebGPU、それ以外ではWebGL2を使います。ページを読み込み直すと反映されます。
options-debug = デバッグ表示
options-debug-description = プレイ中にバックエンド、フレームレート、時計のずれ、タイミング誤差を表示します。
options-demo = オートプレイのデモ
options-demo-play = 再生
options-demo-webgl2 = WebGL2で
options-demo-description = 診断用：同梱の曲を自動で再生します（WebGL2では代替の描画方式を使います）。
options-diagnostics = 診断情報
options-diagnostics-description = 不具合の報告のために、ゲームのバージョンとこのデバイスの設定を表示し、確認してからコピーできます。送信も保存もしません。
options-diagnostics-title = 診断情報
options-diagnostics-note = 「コピー」を押すと、これらの行を英語でクリップボードに入れます。報告に貼り付けて使えます。送信はしません。名前、フォルダー、デバイスの識別子は含みません。
options-diagnostics-copy = コピー
options-diagnostics-copied = コピーしました
options-diagnostics-version = バージョン：{ $version }
options-diagnostics-build = ビルド：{ $platform ->
    [web] Web版
   *[desktop] デスクトップ版
}
options-diagnostics-profile = ビルドプロファイル：{ $profile }
options-diagnostics-system = システム：{ $system }
options-diagnostics-architecture = アーキテクチャ：{ $architecture }
options-diagnostics-browser = ブラウザー：{ $browser }
options-diagnostics-graphics = グラフィックス：{ $graphics }
options-diagnostics-rate = サンプリング周波数：{ $hz } Hz
options-diagnostics-channels = 出力チャンネル数：{ $count }
options-diagnostics-latency = 出力遅延：{ $ms } ms
options-diagnostics-delay-web = 遅延の内訳：ベース { $base } ms · 出力 { $output } ms · 差し引き { $taken } ms
options-diagnostics-delay-coreaudio = 遅延の内訳：バッファー { $buffer } ms · 安全余裕 { $safety } ms · デバイス { $device } ms · 差し引き { $taken } ms
options-diagnostics-delay-whole = 遅延の内訳：出力 { $output } ms · 差し引き { $taken } ms
options-diagnostics-delay-unmeasured = 遅延の内訳：未測定
options-diagnostics-refresh = リフレッシュレート：{ $hz } Hz
options-diagnostics-audio-offset = 音声オフセット：{ $ms } ms
options-diagnostics-visual-offset = 表示オフセット：{ $ms } ms
options-diagnostics-gamepads = 標準のボタン配置のコントローラー：{ $count }
options-diagnostics-other-pads = その他のコントローラー：{ $count }
options-experimental = 実験的な設定
options-experimental-changed = { $count ->
   *[other] { $count }件変更
}
options-experimental-description = ゲームのテスト用のスイッチを、専用の画面で設定します。プレイに必要なものはありません。

## Arrows.

options-noteskin = ノートスキン
options-noteskin-lua-off = { $skin }（Luaは無効）
options-noteskin-description = { $platform ->
    [web] 矢印の見た目です。ゲーム独自のInfinito、ゲームに付属のもの、インポートしたものから選べます。
   *[desktop] 矢印の見た目です。ゲーム独自のInfinito、ゲームに付属のもの、曲フォルダー内のものから選べます。
}
    .advanced = { $platform ->
        [web] Infinitoはゲーム独自の矢印です。設定は下にあります。同梱またはインポートしたノートスキンも選べます。
       *[desktop] Infinitoはゲーム独自の矢印です。設定は下にあります。同梱のノートスキンや曲フォルダー内のものも選べます。
    }
options-noteskin-remove = このノートスキン
options-noteskin-remove-button = 削除
options-noteskin-remove-description = インポートしたノートスキンをこのブラウザーから削除します。
options-pump-noteskin = Pumpの矢印
options-pump-noteskin-same = 上と同じ
options-pump-noteskin-description = Pumpのスタイルを描くノートスキンです。上と同じか、Pump用のノートスキン（パネルごとに独自のアート）を選びます。
options-pump-noteskin-turned = Pumpの譜面では{ $skin }をパネルごとに回して使います
options-pump-noteskin-own = { $platform ->
    [web] パネルごとに独自のアート、インポート済み
    [desktop] パネルごとに独自のアート、曲フォルダー内
   *[game] パネルごとに独自のアート
}
options-pump-noteskin-remove = このPumpのノートスキン
options-pump-noteskin-remove-button = 削除
options-pump-noteskin-remove-description = インポートしたPumpのノートスキンをこのブラウザーから削除します。
options-preview-on = プレビューのスタイル
options-preview-on-description = プレビューで矢印を表示するスタイルです。変更するまでは選曲中のスタイルを使います。この設定は保存されません。

## Controls.

options-bind-layout = 割り当てのスタイル
options-bind-layout-description = デバイスごと、スタイルごとに割り当てを保存します。
options-bind-layout-description-pads = デバイスごと、スタイルごとに割り当てを保存します。コントローラーが2台あると、それぞれがこのスタイルの片方のパッドを{ $one }の割り当てで担当します（先に接続した方が左）。ただしこのスタイル用の割り当てがあればそれを使います。
options-bind-any = 任意のデバイス
options-bind-any-button = 割り当て…
options-bind-any-description = 使うデバイスのキーかボタンを押してから、各レーンに割り当てるキーやボタンを順に押します。コントローラーは、ボタンを一度押すと表示されます。
options-keyboard = キーボード
options-keyboard-bind = 割り当て
options-keyboard-reset = キーをリセット
options-bindings-defaults = 既定
options-bindings-saved = 保存済み
options-keyboard-description = 「割り当て」は各レーンを順に尋ねます。「キーをリセット」はこのスタイルの既定のキーに戻します。
options-key-add = キーを追加
options-key-clear = 消去
options-key-description = 「キーを追加」は次に押したキーをこのレーンに加えます（Escapeで取り消し）。1つのキーは1つのレーンだけで使えます。
options-lane-keys-none = 未設定
options-lane-keys-more = +{ $count }
options-fast-pad-poll = 1ミリ秒ごとに読み取る
options-fast-pad-poll-description = プレイ中にコントローラーを1ミリ秒ごとに読み取ります。入力タイミングを細かく捉えられますが、CPUの負荷が増えます。
options-pads-none = コントローラー
options-pads-none-note = 非対応
options-pads-none-description = { $platform ->
    [web] このブラウザーはコントローラーを読み取れません。
   *[desktop] ここではコントローラーを読み取れません。
}
options-pad-one-pad-each = 1台につき1パッド、{ $style }の割り当て
options-pad-one-pad = 片方のパッド、{ $style }の割り当て
options-pad-nothing-bound = 割り当てなし
options-pad-not-bound = 未割り当て
options-pad-not-connected = 未接続
options-pad-name-xbox = Xboxコントローラー
options-pad-name-playstation = PlayStationコントローラー
options-pad-name-switch = Switchコントローラー
options-pad-name-generic = コントローラー
options-pad-name-numbered = { $name } { $number }
options-pad-connected = { $count ->
   *[other] { $count }台接続中
}
options-pad-bind = 割り当て
options-pad-clear = 消去
options-pad-defaults = 既定に戻す
options-pad-forget = 削除
options-pad-description = コントローラーのボタンを押すと、どれなのかわかるように名前が光ります。「割り当て」は各レーン、続いてStartとBackを尋ねます。「消去」はこのスタイルの割り当てを外します。「既定に戻す」は標準の割り当てに戻します。「削除」はこのコントローラーの保存内容をすべて消します。
options-pad-details = 詳細
options-pad-details-description = システム上の名前：「{ $description }」
options-pad-details-ids = ベンダー { $vendor }、製品 { $product }
options-pad-details-no-ids = ベンダー番号と製品番号は報告されていません。
options-pad-details-mapping-browser = 標準のボタン配置（ブラウザーによる対応付け）
options-pad-details-mapping-sdl = 標準のボタン配置（SDLのコントローラー対応表による）
options-pad-details-mapping-driver = 標準のボタン配置（ドライバーの報告による）
options-pad-details-mapping-standard = 標準のボタン配置
options-pad-details-mapping-none = 標準のボタン配置ではありません。ボタン、軸、ハットは届いた順に番号が付きます。
options-pad-details-controls = ボタン{ $buttons }個、軸{ $axes }本を読み取ります。
options-pad-details-no-controls = ボタンと軸の数は報告されていません。
options-pad-details-hints-ids = ボタン表示：{ $family }（ベンダー番号と製品番号から判別）
options-pad-details-hints-name = ボタン表示：{ $family }（名前から判別）
options-pad-details-hints-unknown = ボタン表示：{ $family }（このモデルは判別できません）
options-pad-details-connected = { $count ->
    [0] 現在は未接続です。
   *[other] 現在{ $count }台接続しています。
}
options-pad-details-copy = 詳細をコピー
options-pad-details-copied = コピーしました
options-pad-style = ボタン表示
options-pad-style-auto = 自動
options-pad-style-auto-detected = 自動（{ $family }）
options-pad-style-generic = 汎用
options-pad-style-description = 絵柄だけを変えます。標準のボタン配置に対応していない操作は、ボタンや軸の番号で表示されます。同じ型のコントローラーはこの設定を共有します。
options-pad-lane-add = ボタンを追加
options-pad-lane-clear = 消去
options-pad-lane-description = 「ボタンを追加」は、次に押したボタンや、スティック・ハットを倒した方向をこのレーンに割り当てます（Escape、コントローラーのBack、ボタンの1秒長押しで取り消し）。1つの操作は1つのレーンだけで使えます。「消去」はこのレーンの割り当てをすべて外します。
options-pad-lane-shared-description = このレーンに使う操作です。片方のパッドに使うスタイルの割り当てを変えると、こちらも変わります。
options-pad-start = Start
options-pad-back = Back
options-pad-start-back-description = StartとBackはすべてのスタイルで共通です。

## Songs.

options-folder-remove = 削除
options-folder-description = このフォルダーから曲を直接読み込みます（StepMania本体のフォルダー、Songsフォルダー、パック、ZIP）。削除しても一覧から外すだけで、ファイルは変更しません。
options-folders = 曲フォルダー
options-folders-add = 追加…
options-folders-rescan = 読み直す
options-folders-description = 曲のフォルダー（StepMania、ITGmania、OutFoxのもの、Songsフォルダー、パック）かパックのZIPを追加します。何もコピーされません。「読み直す」はすべてのフォルダーを最初から読み込みます。
options-folders-songs = { $count }曲
options-folders-songs-reading = { $count }曲、読み込み中…
options-folders-failed = 読み込めない曲：{ $count }曲
options-folders-duplicates = 前のフォルダーと重複：{ $count }パック
options-folders-missing = 見つからないフォルダー：{ $count }個

## Sharing.

options-share-token = アップロード用トークン
options-share-token-set = 設定…
options-share-token-change = 変更…
options-share-token-clear = 消去
options-share-token-is-set = 設定済み
options-share-token-not-set = 未設定
options-share-token-description = アップロードに付けるトークンで、サーバーの運営者から受け取ったものです。設定と一緒に保存されるため、このデバイス上の設定と同じ程度にしか守られません。
options-share-shares = 共有
options-share-list = 一覧…
options-share-shares-note = 自分の分、または全員の分
options-share-shares-no-token = 先にトークンが必要
options-share-shares-description = 自分のトークンで作った共有を、サイズと残り時間とともに一覧します。それぞれリンクのコピー、開く、削除ができます。管理者のトークンでは全員の共有が一覧されます。
options-share-server = サーバー
options-share-server-description = 共有した曲のアップロード先と読み込み元です。起動時に別のアドレスを指定しない限り、ゲーム自身のサーバーです。
options-share-server-default = 既定
options-share-server-custom = カスタム
options-share-about = 共有とは
options-share-about-note = コピーへのリンク
options-share-about-description = 曲やパックの操作にある「共有…」は、そのファイルのコピーをアップロードします。リンクを知っている人は期限が切れるまでそこから遊べます。共有してよいものだけを共有してください。

## Data.

options-history = プレイ履歴
options-history-export = 書き出し
options-history-import = インポート…
options-history-reset = リセット
options-history-importing = プレイをインポート中…
options-history-none = プレイの記録なし
options-history-reading = プレイの記録を読み込み中…
options-history-plays = { $count ->
   *[other] { $count }件のプレイ
}
options-history-description = { $platform ->
    [web] プレイした曲は（途中でやめたものやオートプレイも）、スコアを計算し直せるよう、すべての押下とともに記録されます。「書き出し」はJSON Linesとしてダウンロードし、「インポート」（またはここへのドロップ）はファイルのプレイを追加し、「リセット」は削除します。
   *[desktop] プレイした曲は（途中でやめたものやオートプレイも）、スコアを計算し直せるよう、すべての押下とともに記録されます。「書き出し」は選んだファイルにJSON Linesとして保存し、「インポート」はファイルのプレイを追加し、「リセット」は削除します。
}
options-reset-settings = 設定
options-reset-settings-button = リセット
options-reset-settings-description = { $platform ->
    [web] すべての設定を既定値に戻します。インポートした曲と曲ごとのオフセットは残ります。
   *[desktop] すべての設定を既定値に戻します。曲フォルダーと曲ごとのオフセットは残ります。
}
options-terms-button = 読む
options-terms-description = { $platform ->
    [web] オンラインルームと、サーバーにアップロードする曲についてのきまりです。ゲームのサイトで利用規約を開きます。クレジットにも載っています。
   *[desktop] オンラインルームと、サーバーにアップロードする曲についてのきまりです。Webで利用規約を開きます。クレジットにも載っています。
}
options-privacy-button = 読む
options-privacy-description = { $platform ->
    [web] ゲームとそのオンラインサーバーが保存するプレイヤーの情報と、サーバーが集計する利用統計です。ゲームのサイトでお知らせを開きます。クレジットにも載っています。
   *[desktop] ゲームとそのオンラインサーバーが保存するプレイヤーの情報と、サーバーが集計する利用統計です。Webでお知らせを開きます。クレジットにも載っています。
}
options-usage-stats = 利用統計を送る
options-usage-stats-description = { $platform ->
    [web] オンラインルームでは、どんなデバイスか、前回の接続がどうだったかを、決まった範囲の値でサーバーに伝えます。名前は伝えません。オフにすると何も送りません。
   *[desktop] オンラインルームでは、どんなコンピューターか、前回の接続がどうだったかを、決まった範囲の値でサーバーに伝えます。名前は伝えません。オフにすると何も送りません。
}
options-error-reports = エラーレポートを送る
options-error-reports-description = ゲーム自体に問題が起きたとき（クラッシュ、グラフィックスデバイスの喪失、ゲームを始められないページなど）、どんな種類のエラーかを、パス・アドレス・名前・IDを取り除いたメッセージとともにサーバーへ伝えます。オフにすると何も送りません。
options-error-reports-signal = ブラウザーがグローバル・プライバシー・コントロール（Global Privacy Control）の信号を送っているため、この設定にかかわらず、ゲームはエラーレポートを送りません。
options-reset-folders = 曲フォルダー
options-reset-folders-button = 解除
options-reset-folders-none = なし
options-reset-folders-count = { $count ->
   *[other] { $count }フォルダー
}
options-reset-folders-description = すべての曲フォルダーの読み込みをやめ、一覧から隠した曲の情報とオフセットを削除します。フォルダー内のファイルは削除されず、設定は残ります。
options-reset-songs = インポートした曲
options-reset-songs-button = 削除
options-reset-songs-none = なし
options-reset-importing = インポート中
options-reset-songs-count = { $count ->
    [0] 曲なし
   *[other] { $count }曲
}
options-reset-songs-description = インポートした曲とそのオフセット、インポートしたノートスキンとアナウンサー、共有の背景画像を削除します。設定は残ります。
options-reset-everything = すべて
options-reset-everything-button = リセット
options-reset-everything-description = { $platform ->
    [web] 上の設定、曲、プレイ履歴と、同梱の曲のオフセットです。初めて訪れたときの状態に戻ります。
   *[desktop] 上の設定、曲フォルダー、プレイ履歴と、同梱の曲のオフセットです。初めて起動したときの状態に戻ります（フォルダーの中は何も削除されません）。
}

## Confirmations.

options-confirm-settings = 設定をリセットしますか？
options-confirm-settings-body = スピード、スクロールとノーツの設定、ルール、音量、キー、コントローラーの割り当て、表示の設定、デバイスのキャリブレーションが既定値に戻ります。インポートした曲と曲ごとのオフセットは残ります。
options-confirm-settings-button = リセット
options-confirm-folders = 曲フォルダーの登録を解除しますか？
options-confirm-folders-body = { $count ->
   *[other] { $count }個の曲フォルダーの読み込みをやめ、一覧から隠した曲とパックの情報、フォルダー内の曲のオフセットを削除します。フォルダー内のファイルは削除されず、設定は残ります。
}
options-confirm-folders-button = 解除
options-confirm-songs = インポートした曲を削除しますか？
options-confirm-songs-body = このブラウザーにインポートした曲（{ $songs ->
        [0] インポートした曲なし
       *[other] { $songs }曲
    }）とそのオフセット、インポートしたノートスキンとアナウンサー、共有の背景画像（{ $images ->
        [0] 画像なし
       *[other] { $images }枚
    }）を削除します。設定は残ります。
options-confirm-songs-button = 削除
options-confirm-everything = すべてリセットしますか？
options-confirm-everything-body = { $platform ->
    [web] 設定は既定値に戻り、インポートした曲、ノートスキン、アナウンサーは削除され、{ $plays ->
            [0] プレイ履歴（空）も消去
           *[other] 記録された{ $plays }件のプレイも削除
        }され、同梱の曲のオフセットも戻ります。初めて訪れたときと同じ状態です。
   *[desktop] 設定は既定値に戻り、曲フォルダーの登録は解除され（中のものは何も削除されません）、このコンピューターとすべてのプラグインはオフになり、{ $plays ->
            [0] プレイ履歴（空）も消去
           *[other] 記録された{ $plays }件のプレイも削除
        }され、同梱の曲のオフセットも戻ります。初めて起動したときと同じ状態です。
}
options-confirm-everything-button = すべてリセット
options-confirm-history = プレイ履歴をリセットしますか？
options-confirm-history-body = { $plays ->
   *[other] ここに記録された{ $plays }件のプレイと、それによるベストとランプを削除します。曲と設定は残ります。コピーを残すには先に書き出してください。
}
options-confirm-history-button = 削除
options-confirm-history-export = 先に書き出す
options-confirm-noteskin = このノートスキンを削除しますか？
options-confirm-noteskin-body = { $skin }をこのブラウザーから削除します。以降の曲はInfinitoで表示されます。
options-confirm-pump-noteskin-body = { $skin }をこのブラウザーから削除します。Pumpのスタイルは上の矢印で描かれるようになります。
options-confirm-noteskin-button = 削除
options-confirm-advanced = これらの設定をリセットしますか？
options-confirm-advanced-body = { $count ->
   *[other] 「{ $section }」で変更した上級設定{ $count }件を、既定値に戻します。
}
options-confirm-advanced-button = リセット
options-confirm-announcer = このアナウンサーを削除しますか？
options-confirm-announcer-body = { $platform ->
    [web] { $announcer }をこのブラウザーから削除します。代わりにゲームに付属のアナウンサーが話します。
   *[desktop] { $announcer }を削除します。代わりにゲームに付属のアナウンサーが話します。
}
options-confirm-announcer-button = 削除

## Notices.

options-notice-keys-default = キーボードの{ $style }のキーを既定に戻しました。
options-notice-keyboard-bound = キーボードを{ $style }に割り当てました。
options-notice-pad-bound = { $device }を{ $style }に割り当てました。
options-notice-pad-forgotten = 「{ $device }」の登録を削除しました。
options-notice-moved = { $control }を{ $from }から{ $to }に移しました。
options-notice-added = { $control }を{ $lane }に追加しました。
options-notice-token-set = アップロード用トークンを設定しました。
options-notice-token-cleared = アップロード用トークンを消去しました。
options-notice-settings-reset = 設定をリセットしました。
options-notice-advanced-reset = { $count ->
   *[other] { $count }件の設定を既定値に戻しました。
}
options-notice-announcer-removed = アナウンサーを削除しました。
options-notice-announcer-not-removed = アナウンサーを削除できませんでした：{ $error }
options-notice-announcers-not-listed = アナウンサーを読み込めませんでした：{ $error }
options-notice-noteskin-removed = ノートスキンを削除しました。
options-notice-noteskin-not-removed = ノートスキンを削除できませんでした：{ $error }
options-notice-songs-removed = インポートした曲を削除しました。
options-notice-everything-removed = 設定をリセットし、インポートした曲を削除しました。
options-notice-songs-not-removed = インポートした曲を削除できませんでした：{ $error }
options-notice-everything-reset = すべてリセットしました。
options-notice-history-deleted = プレイ履歴を削除しました。
options-notice-history-not-deleted = プレイ履歴を削除できませんでした：{ $error }
options-notice-rejudge = { $count ->
   *[other] { $count }件の記録済みのプレイを判定し直しています。
}
options-notice-exported = { $count ->
   *[other] { $count }件のプレイを書き出しました。
}
options-notice-exported-to = { $count ->
   *[other] { $count }件のプレイを{ $path }に書き出しました。
}
options-notice-export-failed = プレイを書き出せませんでした：{ $error }
options-notice-importing = プレイをインポート中…
options-notice-importing-kept = プレイ履歴をインポート中…{ $count }件を保存済み。
options-notice-import-gesture = キー、クリック、タップで「インポート」を選ぶと、ブラウザーのファイル選択が開きます。ファイルをこのページにドロップすることもできます。
options-notice-import-busy = 今はプレイ履歴をインポートできません（インポート中か、履歴の読み込みが終わっていません）。
options-history-file-kind = プレイ履歴

## The import's report.

options-import-imported = { $count ->
   *[other] { $count }件をインポート
}
options-import-duplicates = { $count ->
   *[other] { $count }件は記録済み
}
options-import-newer = { $count ->
   *[other] 新しいバージョンのゲームのプレイ{ $count }件を除外
}
options-import-invalid = { $count ->
   *[other] プレイの記録でない{ $count }行を除外
}
options-import-cut = 最初の{ $max }件だけをインポート：残りは別のファイルからインポートしてください
options-import-problem = { $line }行目：{ $problem }
options-import-not-kept = プレイを記録できませんでした：{ $error }

## Dialogs.

options-token-title = アップロード用トークン
options-token-body = 共有サーバーの運営者から受け取ったトークンです。アップロードに付けられ、ゲームが再び表示することはありません。
options-token-placeholder = トークンを貼り付け
options-shares-title-mine = 共有 · 自分の分
options-shares-title-all = 共有 · 全員の分
options-shares-loading = 共有を読み込み中…
options-shares-failed = 共有を読み込めませんでした：{ $error }
options-shares-none = まだ共有はありません。
options-shares-copy = リンクをコピー
options-shares-delete = 削除
options-shares-delete-sure = 本当に削除
options-shares-songs = { $count ->
   *[other] { $count }曲
}
options-shares-unfinished = 未完了
options-shares-never-expires = 無期限
options-shares-expired = 期限切れ
options-shares-expires-minutes = 残り{ $minutes }分
options-shares-expires-hours = 残り{ $hours }時間
options-shares-expires-days = { $days ->
   *[other] 残り{ $days }日
}
options-shares-others = 他の人の共有
options-bind-title-keyboard = キーボードを{ $style }に割り当て
options-bind-title-pad = 「{ $device }」を{ $style }に割り当て
options-bind-title = デバイスを割り当て
options-bind-capture = 記録
options-bind-redo = やり直し
options-bind-skip = スキップ
options-bind-review-pad = 割り当てができました。「保存」「やり直し」「キャンセル」から選べます。
options-bind-capturing = 操作を記録中です。どのボタンも割り当てられます。長押しで取り消します。
options-bind-choose-capture = 「記録」を選ぶと、この項目に使う操作を入力できます。方向入力でボタンを選べます。
options-bind-pads-appear = コントローラーは、ボタンが一度押されると表示されます。
options-bind-skip-help = 「スキップ」は今の割り当てを残します。StartとBackはすべてのスタイルで共通です。
options-bind-waiting = { $control }が離されるのを待っています。
options-bind-help-review-pad = 方向入力で項目を選び、決定で実行します。ボタンの長押しで取り消します。
options-bind-help-review-keys = Enter（またはSpace）で保存し、Escapeで取り消します。
options-bind-help-capturing = Escapeかコントローラーのボタンの長押しで取り消します。
options-bind-help = Escape、コントローラーのBack、またはボタンの長押しで取り消します。
options-bind-step-optional = { $step }（省略可）
options-bind-step-start = Start
options-bind-step-back = Back
options-bind-press-any = 割り当てたいデバイスのキーかコントローラーのボタンを押してください
options-bind-press-start = Startのボタンを押してください（曲を始めます）
options-bind-press-back = Backのボタンを押してください（曲を抜けます）
options-bind-press-lane = { $lane }を押してください
options-bind-press-review = それぞれ押して確かめてください。押している間光ります。
options-bind-skipped = スキップ
options-bind-release-first = 先に{ $control }を離してください。
options-bind-backspace = Backspaceは曲を抜けるキーです。別のキーを押してください。
options-bind-already = { $control }はすでに{ $step }に割り当てられています。別のものを押してください。
options-bind-lane-elsewhere = { $control }は別のスタイルの割り当てでレーンに使われています。別のものを押してください。
options-bind-opposite = { $first }と{ $second }は同じ軸の両端なので、同時に押せません。
options-key-title-pad = { $lane }のボタン
options-key-title = { $lane }のキー
options-key-prompt-pad = コントローラーのボタンを押すか、スティック・ハットをいずれかの方向に倒してください（Escape、コントローラーのBack、ボタンの長押しで取り消し）。
options-key-prompt = キーを押してください（Escape、コントローラーのBack、ボタンの長押しで取り消し）。
options-key-on-pad = コントローラーで押してください。
options-key-is-start = { $control }はこのコントローラーのStartです。別のものを押してください。

## The number forms.


## Controls: touch screens (plan `touch-controls`).

options-touch-controls = タッチ操作
options-touch-controls-buttons = ボタン
options-touch-controls-pad = パッド
options-touch-controls-columns = 列（旧方式）
options-touch-controls-description = タッチスクリーンでの操作方法です。「ボタン」は左下と右下の親指の位置に置きます。8レーン以上はパッドで遊びます。「パッド」はダンスマットのような3×3のパッドです。「列」は今後なくなる旧方式です。
options-touch-hand = 余りのボタン
options-touch-hand-right = 右側
options-touch-hand-left = 左側
options-touch-hand-description = レーン数が奇数のとき余りのボタンを置く側と、横長の画面でパッドが1つのときに置く側です。
options-touch-size = タッチ操作の大きさ
options-touch-size-smaller = 小さめ
options-touch-size-standard = 標準
options-touch-size-larger = 大きめ
options-touch-size-description = ボタンやパッドの表示の大きさです。画面下の角を起点に大きさが変わります。「大きめ」は画面に余裕がある分だけ大きくなります。このデバイスに保存されます。

## Choosers (plan `ui-levels`, stage 5): a row's choices shown
## side by side over Options, each drawn as it looks in the game.

options-chooser-drawing = 描画中…
options-chooser-imported = { $platform ->
    [web] インポート済み
   *[desktop] 曲フォルダー内
}
options-chooser-left-out = 薄く表示されたノーツは省かれます。
options-chooser-behind = 矢印の後ろ
options-chooser-behind-lead = 曲の背景の明るさと、矢印の後ろをどれだけ暗くするかです。
options-chooser-system-pointer = システムのカーソル

## Round ST3: This room and Battle → When you host.

options-room-intent = プレイか観戦か
options-room-keep = 自分の既定にする
options-room-keep-button = 保存
options-room-keep-description = このルームの対戦のルールとルームの設定を、「設定 → バトル → ホストするとき」にコピーします。次に作るルームはこの内容で始まります。ここで変えたルールが自動で既定になることはありません。
options-room-kept = ホストするときの既定として保存しました。
options-room-pending-from = 変更{ $count }件が未適用・ステージ{ $number }から適用
options-room-pending-next = 変更{ $count }件が未適用・次の対戦に適用
options-room-moved-started-stage = 適用する前に対戦が始まりました。この変更はステージ{ $number }から適用されます。
options-room-moved-started-next = 適用する前に対戦が始まりました。この変更は次の対戦に適用されます。
options-room-moved-started-restart = 適用する前に対戦が始まりました。この変更は次の対戦に適用されます。「適用してやり直す」なら、この対戦に適用できます。
options-room-moved-later = 適用する前にステージ{ $was }が始まりました。この変更はステージ{ $number }から適用されます。
options-room-moved-no-stage = この対戦には、この変更を適用できるステージが残っていません。次の対戦に適用されます。
options-room-draw-on = ステージ{ $number }の曲を抽選中です。今適用すると、このステージから適用されます。
options-room-discard = 取り消す
options-room-hosts-only = ホストと共同ホストが変更します。
options-room-owner-only = ルームのホストが変更します。
options-room-cpus-change = 変更…
options-room-cpus-count = { $count ->
    [0] なし
   *[other] CPU{ $count }人
}
options-host-cpus-about = CPU練習はこのCPU対戦相手で始まります。前回のCPU練習のルームを出たときのままです。
options-room-leave-title = 適用せずに出ますか？
options-room-leave-body = 変更したルール{ $count }件はまだ適用されていません。出ると変更は取り消されます。
options-room-leave-confirm = 取り消して出る
options-room-stages-description = 1回の対戦の曲数です。1曲が1ステージです。
options-room-boos-description = オンにすると、ノーツのないところを押したとき、押したプレイヤーに不利になります。全員に同じく適用されます。
options-room-list-size-description = ルームの曲リストに入る曲数です。
options-room-when-full-description = いっぱいのリストに曲を追加したときの動作です。使われていないいちばん古い曲を外すか、新しい曲を受け付けないかを選びます。
options-room-twitch-bans-description = 自分のTwitchチャンネルでバンされた人（「バンとブロック」ではブロックした人も）をルームに入れないようにします。先にTwitchでの許可を求めます。
options-room-intent-description = 「プレイする」はルームのステージをプレイします。「観戦のみ」は観戦だけで、プレイヤーの席を使いません。
options-room-cpus-description = ルームの対戦に加わるCPUプレイヤーです。

options-room-audience-description = 観客用リンクからルームのステージを観ている人たちです。観客席を閉じると、観ている全員が退出し、誰も入れなくなります。
options-room-apply-description = 「適用」でこの変更がルーム全員のルールになります。「取り消す」で今のルームのルールに戻します。

options-dial-speed = 平均的なテンポの曲では、矢印は押すまでの約{ $seconds }秒間、画面に表示されます。
    .advanced = 150 BPMでは、ノーツは拍の約{ $seconds }秒前から見えます。
options-dial-volume-heard = 開いている間、音楽とそれに重なるアナウンサーの声をこの音量で再生します。
options-dial-volume-silent = 音は出ません。
options-dial-announcer = 開いている間、アナウンサーがこの音量で音楽に重ねて話します。
options-dial-announcer-silent = アナウンサーは話しません。音楽はそのまま流れます。
options-dial-audio-later = ゲームの時計より{ $ms }ミリ秒遅れて音楽が聞こえます。
options-dial-audio-earlier = ゲームの時計より{ $ms }ミリ秒早く音楽が聞こえます。
options-dial-audio-none = ゲームの時計どおりに音楽が聞こえます。
options-dial-visual-ahead = 曲の時刻を{ $ms }ミリ秒進めた位置に矢印を描きます。
options-dial-visual-behind = 曲の時刻を{ $ms }ミリ秒戻した位置に矢印を描きます。
options-dial-visual-none = 曲の時刻どおりの位置に矢印を描きます。
options-dial-countdown-off = 曲は自分で始めます。
options-dial-countdown = 選んだ曲は{ $seconds }秒後に自動で始まります。
options-dial-song-end-fade-off = 最後のノーツのすぐあとにプレイが終わります。
options-dial-song-end-fade = 最後のノーツのあと、音楽が{ $seconds }秒かけてフェードアウトします。
options-dial-stages-open = ホストが終えるまで対戦が続きます。
options-dial-stages = { $stages }ステージの対戦です。
options-dial-list-size = ルームのリストには最大{ $songs }曲入ります。
options-dial-shocks = 1回の攻撃で、相手のレーンにショックが{ $shocks }個入ります。
options-dial-at-once = 1人のプレイヤーに同時に向かう攻撃は、最大{ $attacks }件です。
options-dial-at-once-any = 1人のプレイヤーに同時に向かう攻撃の数に制限はありません。

options-side-dancing-hand-off = フィールドの横に手は出ません。
options-side-dancing-hand-on = フィールドの横で手が譜面を踊ります。
options-side-lyrics-off = プレイ中に歌詞は出ません。
options-side-lyrics-on = 曲に合わせて歌詞が出ます。
options-side-ghost-off = 自分のスコアだけです。
options-side-ghost-on = ベストよりどれだけ先か後ろかを表示します。
options-side-reverse-off = 矢印は画面の上へ動きます。
options-side-reverse-on = 矢印は画面の下へ動きます。
options-side-practice-off = ライフがなくなるとプレイが終わります。
options-side-practice-on = ライフがなくなってもプレイは終わりません。
options-side-clap-off = 音楽だけです。
options-side-clap-on = すべてのノーツにぴったり合わせて手拍子が鳴ります。
options-side-usage-stats-off = このデバイスについて何も送りません。
options-side-usage-stats-on = オンラインのルームで、このデバイスの種類を送ります。
options-side-error-reports-off = 問題が起きても何も送りません。
options-side-error-reports-on = 起きた問題を、名前を除いて送ります。
options-side-show-advanced-off = 多くのプレイヤーに必要な設定だけです。
options-side-show-advanced-on = すべての設定を表示します。
options-side-boos-off = ノーツのないところを押しても何も起きません。
options-side-boos-on = ノーツのないところを押すと、ライフとスコアが減ります。
options-side-attacks-off = 誰も攻撃を送りません。
options-side-attacks-on = パワーゲージが満タンになると、ほかのプレイヤーのレーンにショックを送ります。
options-side-mid-match-off = 新しく来た人は次の対戦を待ちます。
options-side-mid-match-on = 新しく来た人は次のステージから加わります。
options-side-intent-off = ルームのステージをプレイします。
options-side-intent-on = ほかの人のプレイを観戦します。
options-side-deltas-off = 判定の下に数字は出ません。
options-side-deltas-on = 各判定がどれだけ早かったか遅かったかを表示します。
options-side-snap-off = ノーツはフレームごとの位置に描きます。
options-side-snap-on = 最も近いフレームで、ノーツを判定ラインにぴったり重ねて描きます。
options-side-movies-off = 曲本来の背景のままです。
options-side-movies-on = 背景の切り替えがない曲では、後ろで動画が流れます。
options-side-over-pictures-off = 曲の背景画像をそのまま表示します。
options-side-over-pictures-on = 曲の背景画像の上に生成背景を描きます。
options-side-mine-sound-off = 地雷は無音です。
options-side-mine-sound-on = 地雷やショックを踏むと音が鳴ります。
options-side-fast-poll-off = コントローラーは通常どおり読み取ります。
options-side-fast-poll-on = プレイ中、コントローラーを1ミリ秒ごとに読み取ります。
options-side-pump-on-five-off = Pumpシングルの譜面はPumpのままです。
options-side-pump-on-five-on = Pumpシングルの譜面を5keyでも遊べます。
options-side-five-on-pump-off = 5keyの譜面は5keyのままです。
options-side-five-on-pump-on = 5keyの譜面をPumpシングルでも遊べます。
options-side-without-onigiri-off = 譜面のおにぎりノーツはそのままです。
options-side-without-onigiri-on = おにぎりノーツを除いた版を追加します。
options-side-no-stretch-off = すべての組み合わせが残ります。
options-side-no-stretch-on = 幅の広い組み合わせを省きます。
options-side-hand-in-battle-off = バトルのステージでは手は出ません。
options-side-hand-in-battle-on = バトルのステージでも手が踊ります。
options-side-chat-names-off = メッセージだけです。
options-side-chat-names-on = 各メッセージの前に書いた人の名前が付きます。
options-side-debug-off = プレイの上に何も出ません。
options-side-debug-on = プレイの上にフレームレートとタイミングの数値を出します。
options-side-profanity-off = 乱暴な言葉はありません。
options-side-profanity-on = アナウンサーが乱暴な言葉を使うことがあります。
options-side-charge-off = ノーツはそろって拍ごとにチャージします。
options-side-charge-on = 各ノーツが、判定の時刻に向けてそれぞれチャージします。
options-side-onigiri-off = おにぎりのレーンは四角です。
options-side-onigiri-on = おにぎりのレーンはおにぎりの形です。
options-side-shock-arrows-off = ショックをトゲのある地雷で描きます。
options-side-shock-arrows-on = ショックをレーンの矢印の形で描きます。
options-side-explosions-off = ヒットに光は出ません。
options-side-explosions-on = ヒット、ホールド、地雷ごとに光ります。
options-side-receptor-fill-off = 判定ラインの中は空です。
options-side-receptor-fill-on = 判定ラインの内側がうっすら塗られます。
options-side-hit-variation-off = どの光も同じ向きです。
options-side-hit-variation-on = ヒットごとに光の向きが変わります。

options-hint-finer = 細かく
options-hint-choice = 選択
options-hint-choose = 決定

options-explain-difficulty-easy = 拍の前後で許される幅が広くなり、ミスで減るライフは5分の1になります。
options-explain-difficulty-normal = このゲームの標準のバランスです。
options-explain-difficulty-hard = 拍にもっと近く押す必要があり、ミスで減るライフは2倍になります。
options-explain-turn-off = 矢印はそれぞれ自分のレーンのままです。
options-explain-turn-mirror = 左と右、下と上が入れ替わります。
options-explain-turn-left = 譜面を左に90度回します。上の矢印が左に来ます。
options-explain-turn-right = 譜面を右に90度回します。上の矢印が右に来ます。
options-explain-turn-shuffle = プレイごとにレーンの順番が変わります。
options-explain-scroll-normal = 矢印は一定のスピードで動きます。
options-explain-scroll-boost = 矢印は判定ラインに近づくほど速くなります。
options-explain-scroll-brake = 矢印は判定ラインに近づくほど遅くなります。
options-explain-scroll-wave = 矢印は速くなったり遅くなったりします。
options-explain-speed-source-mine = どの譜面も自分のスピードで流れます。
options-explain-speed-source-chart = 独自のスピードを持つ譜面は、そのスピードで流れます。
options-explain-ruleset-mode-preset = すべての譜面を下のルールセットで判定します。
options-explain-ruleset-mode-game = 各譜面を、作られたゲームのルールで判定します。それ以外は下のルールセットです。
options-explain-ruleset-mode-danoni = すべての譜面をDancing☆Onigiriのルールで判定します。
options-explain-ruleset-ddi = このゲーム独自のタイミング、ライフ、スコアです。
options-explain-ruleset-itg = StepManiaのSimply Loveテーマが採用している、In The Grooveのルールです。
options-explain-ruleset-itg-fa = 同じルールに、最高判定の内側のさらに狭い判定幅を加えたものです。
options-explain-ruleset-sm5 = StepMania 5の標準のルールです。
options-explain-ruleset-ddr = そのDDRのルールに近いものです。正確な数値は公開されていません。
options-explain-ruleset-ffr = FlashFlashRevolutionのルール（R^3）です。
options-explain-holds-game = Pumpの譜面ではティック式、それ以外は終わりで1回判定します。
options-explain-holds-dance = ホールドの終わりで1回判定します。
options-explain-holds-ticked = 押している間は一定の間隔で判定し、そのたびにコンボとスコアに加算されます。
options-explain-fail-immediate = ライフが空になると、すぐに曲が終わります。
options-explain-fail-delayed = ライフが空になると失敗になりますが、曲の最後まで続きます。
options-explain-fail-end = 最後にライフが空のままのときだけ失敗です。
options-explain-fail-off = 失敗になりません。
options-explain-song-ending-after = 最後のノーツのすぐあとにリザルトを開きます。
options-explain-song-ending-music = 音楽が終わるまで画面が続きます。最後のノーツのあとはリザルトへ進めます。
options-explain-fail-part-after = ライフが尽きたあと
options-explain-fail-part-end = 曲の終わり
options-explain-level-own = ルールセット本来の値です。
options-explain-judge-justice = いちばん狭い判定幅です。
options-explain-life-bar = ミスで減り、ヒットで増えるバーです。
options-explain-life-battery = いくつかのライフです。Greatより下の判定、地雷、離したホールドのたびに1つ減ります。
options-explain-ddr-normal = 標準のゲージです。
options-explain-ddr-life4 = ライフ4つです。
options-explain-ddr-risky = ライフ1つです。
options-explain-ddr-flare = 回復しません。レベルがランクとして残ります。
options-explain-ddr-floating = 空になるたびにレベルが1つ下がります。
options-explain-danoni-first = 譜面が用意している最初のゲージです。
options-explain-danoni-original = 4分の1から始まり、空になったときだけ失敗です。
options-explain-danoni-light = Originalと同じで、回復が2倍の速さです。
options-explain-danoni-heavy = 半分から始まり、回復が遅く、ミスで多く減ります。
options-explain-danoni-no-recovery = 満タンから始まり、回復しません。
options-explain-danoni-sudden-death = 1回のミスで失敗です。
options-explain-danoni-practice = ライフが減らず、失敗になりません。
options-explain-danoni-border-normal = 最後に10分の7以上残っていればクリアです。
options-explain-danoni-border-easy = Normal（ボーダー）と同じで、回復が2倍の速さです。
options-explain-danoni-border-hard = 満タンから始まり、回復は少なく、空になったときだけ失敗です。
options-explain-excessive-chart = 作品の指定どおりです。
options-explain-excessive-off = 空打ちでライフは減りません。
options-explain-excessive-on = 早すぎる空打ちでライフが減ります。
options-explain-score-score = スコアです。長い譜面ほど高くなります。
options-explain-score-percent = 完璧なプレイにどれだけ近いかを100で表します。
options-explain-video-auto = 動画が流れます。ゲームを重くする動画は、その曲の残りの間は止まります。
options-explain-video-on = 動画は常に流れます。
options-explain-video-off = 動画は流れず、曲の画像が出ます。
options-explain-announcer-bundled = ゲームに同梱されています。
options-explain-announcer-lines-none = アナウンサーは何も話しません。プレイ中も、それ以外でも話しません。選んだ声は残ります。
options-explain-announcer-lines-sparse = コメントが少なくなり、静かな時間が長くなります。曲の始まり、コンボ、コンボが途切れたとき、曲の終わりは今までどおり伝えます。
options-explain-announcer-lines-normal = ゲームの標準どおりのアナウンサーです。曲の間にコメントし、状況が変わると声をかけます。
options-explain-announcer-lines-noisy = コメントが多くなり、間隔が短く、曲の早いうちから話し始めます。
options-explain-language-system = このデバイスの言語に合わせます。
options-explain-graphics-auto = ブラウザーにあればWebGPU、なければWebGL2です。
options-explain-graphics-webgl2 = 常にWebGL2です。WebGPUがうまく動かないブラウザー向けです。
options-explain-motion-system = このデバイスの設定に合わせます。
options-explain-motion-on = 何もスライドせず、絵も止まります。
options-explain-motion-off = メニューがスライドし、絵が動きます。
options-explain-motion-unknown = このアプリはここではシステムの設定を読めないため、メニューも絵も動きます。
options-motion-would-move = あなたには止めて見せています。実際は動きます。
options-explain-ratings-song = 譜面作者が付けた数字です。
options-explain-ratings-msd = 譜面のパターンから計算します。キーボードでのプレイ向けです。
options-explain-ratings-ddi = このゲーム独自の推定です。シングルの譜面向けです。
options-explain-center-off = 譜面は追加しません。
options-explain-center-missing = 曲にない難易度にだけ追加します。
options-explain-center-all = すべての難易度に追加します。
options-explain-ahead-everything = ルームのリストのすべての曲です。動画は除きます。
options-explain-ahead-likely = 次に来そうな8曲です。最大128 MBです。
options-explain-ahead-off = 曲が選ばれてから読み込みます。
options-explain-stage-results-split = ステージの結果と対戦の順位を別々のタブに表示します。全員の結果がそろうと、順位のタブに自動で切り替わります。
options-explain-stage-results-combined = 1つの表に、各プレイヤーのステージの結果と対戦の順位を並べて表示します。
options-explain-chat-off = ステージ中にチャットは出ません。
options-explain-chat-emotes = チャットのエモートがフィールドの後ろを流れます。
options-explain-chat-messages = エモートとメッセージがフィールドの後ろを流れます。
options-explain-host-chat-off = 自分のチャットは出ません。
options-explain-host-chat-emotes = 自分のチャンネルのエモートがフィールドの後ろを流れます。
options-explain-host-chat-messages = 自分のチャンネルのエモートとメッセージがフィールドの後ろを流れます。
options-explain-emotes-twitch = Twitchのエモートだけです。
options-explain-emotes-others = チャンネルの7TV、BetterTTV、FrankerFaceZのエモートも出ます。
options-explain-full-remove = 使われていないいちばん古い曲が外れて、場所を空けます。
options-explain-full-refuse = 曲が外されるまで、新しい曲は追加できません。
options-explain-bans-off = Twitchを理由に入れなくなる人はいません。
options-explain-bans-bans = 自分のチャンネルでバンされた人は入れません。
options-explain-bans-blocks = 自分のチャンネルでバンされた人と、自分がブロックした人は入れません。
options-scene-first-place = 1位
options-scene-lyric = ネオンの雨の下で 明るくなるまで踊ろう
options-stats-slip-client = アプリの種類（デスクトップ、ウェブ）
options-stats-slip-system = { $platform ->
    [web] OSの名前（Windows、Android、iOS など）
   *[desktop] OSの名前（Windows、macOS、Linux）
}
options-stats-slip-device = { $platform ->
    [web] デバイスの種類（スマートフォン、タブレット、コンピューター）
   *[desktop] デバイスの種類（コンピューター）
}
options-stats-slip-drawing = { $platform ->
    [web] グラフィックス（WebGPU、WebGL2）
   *[desktop] グラフィックス（Metal、Vulkan、DirectX 12、OpenGL）
}
options-stats-slip-touch = タッチスクリーン（あり、なし）
options-stats-slip-version = ゲームのバージョン（{ $version }）
options-stats-slip-connections = 接続の回数と試した回数（1、2、3〜4 など）
options-stats-slip-reconnect = 再接続したときは、前の接続について：
options-stats-slip-ended = どう終わったか（閉じた、途切れた など、コード）
options-stats-slip-lasted = 続いた時間（範囲）
options-stats-slip-away = { $platform ->
    [web] バックグラウンドにあった時間（範囲）
   *[desktop] ウィンドウが隠れていた時間（範囲）
}
options-stats-slip-alive = { $platform ->
    [web] 接続を保つメッセージへの答え（あり、なし）
   *[desktop] 接続を保つメッセージ（アプリが自分で保つ）
}
options-stats-slip-round-trip = サーバーまでの往復時間（範囲）
options-stats-slip-never = どれも、決まった一覧の中の値か、範囲です。名前、アカウント、アドレス、ルーム、曲は入っていません。
options-error-slip-kind = エラーの種類（クラッシュ、処理されなかったエラー、グラフィックスの喪失や不在、起動できない）
options-error-slip-screen = 画面の種類（スタート、選曲、プレイ、ルーム、観戦、設定、エディター、その他）
options-error-slip-message = エラーのメッセージ（整理したもの）。たとえば：
options-error-slip-never = ページのアドレスは入りません。メッセージから、パス、アドレス、引用符で囲まれた文字列、長い数字、IDを取り除きます。
options-language-name-en = 英語
options-language-name-ja = 日本語
options-chooser-cursor-button = ボタン
