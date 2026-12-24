## The announcer studio.

-studio-button-add-recording = 録音を追加
-studio-button-which-line = どのセリフ？

studio-title = アナウンサースタジオ

studio-heading = アナウンサースタジオ

studio-intro = { $platform ->
    [web] 自分の声の録音を下のセリフにドロップするか、セリフの「{ -studio-button-add-recording }」ボタンで追加します。作ったアナウンサーはゲームで使ったり、書き出して共有したりできます。
   *[desktop] 自分の声の録音は、下の各セリフの「{ -studio-button-add-recording }」ボタンで追加します。作ったアナウンサーはゲームで使ったり、書き出して共有したりできます。
}

studio-icons-help = ▶で録音や例を再生します。目のボタンでは、ゲームの中でそのセリフが言われる画面を見られます。

studio-name = 名前
studio-name-hint = アナウンサーの名前

studio-author = 作者
studio-author-hint = 作った人

studio-license = ライセンス
studio-license-hint = ほかの人が使える条件

studio-examples = 例：{ $set }

studio-use-in-game = ゲームで使う

studio-export = 書き出す…

studio-save = { $file }を保存

studio-too-big = パックが保存できる上限（音声ファイル{ $files }個、{ $megabytes } MB）を超えています。末尾の音声ファイルは除外されます。

studio-languages-none = 録音は1つの言語です。言語を指定するか、別の言語を追加すると、複数言語のパックになります。

studio-languages-one = 録音は{ $language }です。別の言語を追加すると、複数言語のパックになります。

studio-languages-many = 言語ごとに録音が分かれています。ここで選んだ言語の録音が表示されます。

studio-name-language = 言語を指定…
studio-add-language = 言語を追加…

studio-remove-language = { $language }を削除

studio-mixed = { $state ->
   *[off] 言語のミックス：オフ
    [on] 言語のミックス：オン
}

studio-mixed-description = プレイヤーが「ミックス」も選べるようになります。各セリフの録音をすべての言語から選びます。

studio-language-title-name = 録音の言語は？
studio-language-note-name = これまでの録音の言語です。
studio-language-title-add = 言語を追加
studio-language-note-add = セリフは言語ごとに録音します。追加した言語が表示されます。

studio-recorded-in = 録音のある言語：{ $languages }。

studio-take-tags = タグ：{ $tags }

studio-take-tags-button = タグ…

studio-tags = タグ（{ $count }）

studio-tags-help = タグは録音に付ける自分用の単語です。プレイヤーがオフにできるタグは、設定の「サウンド」でアナウンサーの下に項目として表示されます。

studio-tag-used = { $count ->
   *[other] { $count }件の録音に付いています。
}

studio-tag-switchable = { $state ->
   *[off] プレイヤーがオフにできる：いいえ
    [on] プレイヤーがオフにできる：はい
}

studio-tag-label = 設定での名前
studio-tag-label-hint = 表示される名前

studio-tag-default = { $state ->
   *[off] 最初の状態：オフ
    [on] 最初の状態：オン
}

studio-tag-default-description = オン：プレイヤーがオフにするまで、このタグの録音が使われます。オフ：プレイヤーがオンにするまで使われません。

studio-tag-off-instead = オフにすると「{ $line }」の録音がなくなり、代わりに「{ $instead }」が流れます。
studio-tag-off-silent = オフにすると「{ $line }」の録音がなくなり、その場面では何も流れません。
studio-tag-off-shown = オフにすると「{ $line }」の録音がなくなり、その場面は画面に表示されるだけになります。

studio-tag-off-instead-in = オフにすると{ $language }の「{ $line }」の録音がなくなり、代わりに「{ $instead }」が流れます。
studio-tag-off-silent-in = オフにすると{ $language }の「{ $line }」の録音がなくなり、その場面では何も流れません。
studio-tag-off-shown-in = オフにすると{ $language }の「{ $line }」の録音がなくなり、その場面は画面に表示されるだけになります。

studio-tags-title = { $file }のタグ
studio-tags-note = 選ぶとタグを付けたり外したりできます。自分のタグの後に並ぶのはおすすめの単語です。

studio-tag-on = ● { $tag }

studio-tag-new = 新しいタグ…
studio-tag-new-title = 新しいタグ
studio-tag-new-note = 1語で：英小文字、数字、- と _（24文字まで）。
studio-tag-not-a-word = 英小文字、数字、- と _ だけを使ってください（24文字まで）。

studio-take-also = ほかのセリフでも使用：{ $lines }。

studio-take-also-button = ほかのセリフにも…

studio-take-shared-name = { $file }（共有）

studio-take-shared = 「{ $line }」用の録音を、このセリフでも使います。

studio-take-unshare = このセリフでは使わない

studio-also-title = ほかのセリフにも使う
studio-also-note = { $file }は1つのまま保存され、選んだセリフそれぞれで使われます。

studio-lost-refused = スクリプトを実行できませんでした（{ $error }）。録音はフォルダーから読み込みました。
studio-lost-script = スクリプトはそのままでは保存されません。読み込んだ内容から、スタジオが新しく書き出します。
studio-lost-settings = パック独自の設定（{ $names }）は引き継がれません。録音は既定の設定で読み込みました。
studio-lost-by-language = スクリプトがゲームの言語で録音を選んでいます。英語の場合として読み込みました。
studio-lost-weights = 一部の録音の出やすさは引き継がれません。どの録音も同じ確率で使われます。
studio-lost-every-language = { $count ->
   *[other] すべての言語で使われる録音{ $count }件を、{ $language }に入れました。
}
studio-lost-two-languages = { $count ->
   *[other] 2つの言語で使われている録音{ $count }件は、最初の言語に入れました。
}
studio-lost-marks = { $count ->
   *[other] 複数のセリフに使われ、セリフごとに再生する場面や扱いが違う録音{ $count }件は、最初の設定をすべてのセリフに使います。
}

studio-advanced = 詳細設定

studio-import-zip = ZIPからパックをインポート…
studio-import-folder = パックのフォルダーをインポート…

studio-import-description = ここで作ったパックやStepMania向けのアナウンサーパックをインポートできます。録音は対応するセリフに振り分けられます。

studio-tidy = { $state ->
   *[off] 録音を整える：オフ
    [on] 録音を整える：オン
}

studio-tidy-description = 各録音の前後の無音を切り取り、音量をゲーム付属のアナウンサーにそろえます。

studio-stepmania = { $state ->
   *[off] StepMania向けにも：オフ
    [on] StepMania向けにも：オン
}

studio-stepmania-description = StepManiaが読み込める音声形式（MP3、WAV、Ogg Vorbis）で書き出し、それ以外の形式はWAVに変換します。

studio-details = { $state ->
   *[off] 詳細表示：オフ
    [on] 詳細表示：オン
}

studio-details-description = 各セリフのフォルダーと、各録音を整えた内容を表示します。

studio-unsorted = 未分類（{ $count }）

studio-unsorted-help = { $platform ->
    [web] 「{ -studio-button-which-line }」を押すと、録音を聞きながらセリフを選べます。下のセリフにドロップすることもできます。
   *[desktop] 「{ -studio-button-which-line }」を押すと、録音を聞きながらセリフを選べます。
}

studio-section-select = 選曲画面
studio-section-play = プレイ中
studio-section-results = リザルト画面
studio-section-battle = バトル中
studio-section-battle-note = バトルでのみ再生されます。ここで聞ける場面はまだありません。パックにない場合、その場面は画面に小さく表示されます。

studio-line-ready = 準備
studio-line-here-we-go = スタート
studio-line-restart = リスタート

studio-line-comment-hot = 絶好調
studio-line-comment-good = 順調
studio-line-comment-danger = ピンチ

studio-line-comment-oni = ライフ制

studio-line-remark-rough = 苦戦
studio-line-remark-even = 安定
studio-line-remark-strong = 好調
studio-line-remark-on-fire = 神がかり

studio-line-combo = { $combo }コンボ

studio-line-combo-overflow = さらにコンボ

studio-line-combo-stopped = コンボ切れ
studio-line-full-combo = フルコンボ

studio-line-full-combo-w1 = フルコンボ（最高判定のみ）

studio-line-full-combo-w2 = フルコンボ（上位2判定のみ）

studio-line-full-combo-w3 = フルコンボ（上位3判定のみ）

studio-line-lamp = プレイの終わり：{ $lamp }

studio-line-last-life = ラストライフ
studio-line-life-lost = ライフ減少
studio-line-comeback = 持ち直し
studio-line-retort = ツッコミ
studio-line-spot-clean = 苦手箇所を突破
studio-line-spot-clean-first = 苦手箇所を初めて突破
studio-line-spot-ahead = 苦手箇所の前
studio-line-cleared = クリア
studio-line-failed = 失敗
studio-line-quit = 中断
studio-line-first-clear = 初クリア
studio-line-new-record = 新記録

studio-line-letter = DDIの評価{ $grade }

studio-line-near-next = 次の評価まであと少し

studio-line-grade = 評価{ $grade }

studio-line-grade-failed = 失敗したプレイ（{ $grade }）

studio-line-cheer = 声援

studio-line-select-intro = 選曲

studio-line-select-new = 新しい譜面
studio-line-select-repeat = もう一度
studio-line-select-hard = 難しい譜面
studio-line-select-general = ほかの譜面
studio-line-select-chasing = 記録更新に挑戦
studio-line-select-favorite = お気に入り
studio-line-select-stretch = 背伸び
studio-line-select-comfortable = 余裕
studio-line-battle-match-begin = 対戦開始
studio-line-battle-stage-begin = ステージ開始
studio-line-battle-final-stage = ファイナルステージ
studio-line-battle-life-critical = ライフ危険
studio-line-battle-attack-incoming = 攻撃接近
studio-line-battle-attack-launched = 攻撃発動
studio-line-battle-step-up = ステップアップ
studio-line-battle-step-down = ステップダウン
studio-line-battle-survivors = 残り{ $count }人
studio-line-battle-eliminated = ステージからアウト
studio-line-battle-stage-won = ステージ1位
studio-line-battle-stage-not-won = ステージ1位ならず
studio-line-battle-stage-drawn = ステージ1位タイ
studio-line-battle-song-finished = 1位のまま曲の最後まで
studio-line-battle-match-won = 対戦1位
studio-line-battle-match-not-won = 対戦1位ならず
studio-line-battle-match-drawn = 対戦1位タイ

studio-line-battle-last-one-standing = 最後のひとり

studio-line-battle-stage-first = ステージ：1位
studio-line-battle-stage-first-shared = ステージ：1位タイ
studio-line-battle-stage-second = ステージ：2位
studio-line-battle-stage-third = ステージ：3位
studio-line-battle-stage-placed = ステージ：4位以下

studio-line-battle-standings-lead = 順位：トップに
studio-line-battle-standings-up = 順位：アップ
studio-line-battle-standings-down = 順位：ダウン

studio-line-battle-match-first = 対戦：1位
studio-line-battle-match-first-shared = 対戦：1位タイ
studio-line-battle-match-second = 対戦：2位
studio-line-battle-match-third = 対戦：3位
studio-line-battle-match-placed = 対戦：4位以下

studio-line-battle-mark-knockout = マーク：ノックアウト
studio-line-battle-mark-climbed-back = マーク：はい上がり
studio-line-battle-mark-every-shock-dodged = マーク：ショック全回避
studio-line-battle-mark-never-in-trouble = マーク：ピンチ知らず

studio-when-ready = 曲が始まるときに再生します。
studio-when-here-we-go = 最初のノーツの直前に再生し、その0.5秒前に言い終わります。
studio-when-restart = 曲をすぐにリスタートしたときに再生します（Rを長押し、または2回押し）。
studio-when-comment-hot = ライフが満タンの間、ときどき再生します。DDIのルールでは、「好調」や「神がかり」がないアナウンサーで、その代わりにだけ再生します。
studio-when-comment-good = それ以外のとき、ときどき再生します。DDIのルールでは、「安定」がないアナウンサーで、その代わりにだけ再生します。
studio-when-comment-danger = ライフが尽きそうな間、10秒ごとに再生します。
studio-when-comment-oni = ライフを個数で数えるゲージ（バッテリー）では、10秒ごとに再生します。
studio-when-remark-rough = DDIのルールで、最近のステップにずれやミスが多くなると一度だけ再生し、しばらく持ち直してから再びそうなるまでは再生しません。
studio-when-remark-even = DDIのルールで、最近のステップがまずまずの間、ときどき再生します。
studio-when-remark-strong = DDIのルールで、最近のステップがとても良い間、ときどき再生します。
studio-when-remark-on-fire = DDIのルールで、最近のステップがほぼすべてぴったりの間、ときどき再生します。

studio-when-combo = { $count }ノーツ連続でつないだときに再生します。

studio-when-combo-past-1000 = { $count }ノーツ連続でつないだとき、「さらにコンボ」の代わりに再生します。

studio-when-combo-overflow = 1000コンボを超えてから、100ノーツつなぐごとに再生します。
studio-when-combo-stopped = 50コンボを超えてから、ミスでコンボが途切れたときに再生します。
studio-when-full-combo = ミスなく最後のノーツを叩いたときに再生します。
studio-when-full-combo-w1 = 全ノーツが最高判定なら、最後のノーツを叩いたときに再生します。
studio-when-full-combo-w2 = 全ノーツが上位2判定なら、最後のノーツを叩いたときに再生します。
studio-when-full-combo-w3 = 全ノーツが上位3判定なら、最後のノーツを叩いたときに再生します。
studio-when-last-life = ライフを個数で数えるゲージで、残り1つになったときに再生します。
studio-when-life-lost = ライフを個数で数えるゲージで、1つ減ったときに再生します。
studio-when-comeback = ライフが尽きかけたあと、半分より上まで戻ってしばらく保ったときに、ノーツが続く間に再生します。1プレイに2回まで。失敗しないプレイ、ライフを個数で数えるゲージ、バトルでは再生しません。
studio-when-retort = ほめるセリフの最中か直後に、ステップのミスなどのミスがあったときに、ほめるセリフを途中で止めて、コンボ切れのセリフの代わりに再生します。苦手箇所を突破したセリフのあとは、その箇所を抜けたことに変わりはないので再生しません。1プレイに2回まで、間をあけて。プレイの始まってすぐには再生しません。
studio-when-cleared = 最後のノーツが判定されたときに再生します。
studio-when-spot-clean = この譜面の最近のプレイでミスが続いている箇所を、ミスなく抜けたときに、その箇所の終わりで再生します。1譜面に3箇所まで。何度かプレイした譜面を自分でプレイするときだけ再生します。
studio-when-spot-clean-first = 同じく、その箇所をこれまでのプレイで一度もミスなく抜けたことがないときに再生します。アナウンサーにこのセリフがなければ「苦手箇所を突破」を再生します。
studio-when-spot-ahead = そうした箇所が始まる直前に、最初のステップの4拍前に言い終わるように再生します。ただし、そのステップの1秒前より遅くも、2秒前より早くもなりません。長い録音ほど早く始まります。ほかのセリフの再生中は待ち、そのステップまでに言い終わるときだけ再生します。

studio-when-lamp-break-flag = DDIのルールで、ミスが1回だけのプレイ（BREAK FLAG）の終わりに、「クリア」の代わりに再生します。
studio-when-lamp-full-combo = DDIのルールで、ミスのないプレイ（FULL COMBO）の終わりに、「クリア」の代わりに再生します。
studio-when-lamp-great-flag = DDIのルールで、ミスがなく、Greatが1つだけで残りがGlorious以上のプレイ（GREAT FLAG）の終わりに、「クリア」の代わりに再生します。
studio-when-lamp-glorious-full-combo = DDIのルールで、全ステップがGlorious以上のプレイ（GLORIOUS FULL COMBO）の終わりに、「クリア」の代わりに再生します。
studio-when-lamp-glorious-flag = DDIのルールで、Gloriousが1つだけで残りがAmazing以上のプレイ（GLORIOUS FLAG）の終わりに、「クリア」の代わりに再生します。
studio-when-lamp-amazing-full-combo = DDIのルールで、全ステップがAmazing以上で、すべてAbsoluteではないプレイ（AMAZING FULL COMBO）の終わりに、「クリア」の代わりに再生します。
studio-when-failed = ライフが尽きたときに再生します。
studio-when-quit = プレイヤーが中断した曲のリザルトで再生します。
studio-when-first-clear = 譜面を初めてクリアしたリザルトで再生します。
studio-when-new-record = 以前プレイした譜面の自己ベストを更新したリザルトで再生します。
studio-when-evaluation-full-combo-w1 = 全ノーツが最高判定のフルコンボのリザルトで再生します。
studio-when-evaluation-full-combo-w2 = 全ノーツが上位2判定のフルコンボのリザルトで再生します。
studio-when-evaluation-full-combo-w3 = 全ノーツが上位3判定のフルコンボのリザルトで再生します。
studio-when-evaluation-full-combo = それ以外のフルコンボのリザルトで再生します。

studio-when-grade-aaaaa = 再生されません。この評価を出すルールはありません。

studio-when-grade-aaaa = 最高評価のリザルトで再生します。
studio-when-grade-aaa = 2番目に高い評価のリザルトで再生します。
studio-when-grade-aa = 3番目に高い評価のリザルトで再生します。
studio-when-grade-a = 4番目に高い評価のリザルトで再生します。
studio-when-grade-b = 5番目に高い評価のリザルトで再生します。
studio-when-grade-c = 6番目に高い評価のリザルトで再生します。
studio-when-grade-d = クリアになる最低評価のリザルトで再生します。
studio-when-grade-failed = 失敗した曲のリザルトで再生します。

studio-when-letter = DDIのルールのリザルトで、評価{ $grade }が出たときに再生します。

studio-when-letter-absolute = DDIのルールのリザルトで、Absolute Ditoが出たときに再生します。全ステップがAbsoluteです。

studio-when-near-next = DDIのルールのリザルトで、評価と記録のセリフのあと、あと1ノーツ良い判定なら次の評価に届いたときに再生します。SSSとAbsolute Ditoのあと、バトルでは再生しません。

studio-when-cheer = 3番目に高い評価以上なら、リザルトのセリフの2.5秒後に再生します。
studio-when-select-intro = 選曲画面が表示されるたびに再生します。プレイ後に戻ったときも再生します。
studio-when-select-new = このルールで一度もプレイしていない譜面を選んだときに再生します。
studio-when-select-repeat = 今回の起動中にすでにプレイした譜面を選ぶと再生します。
studio-when-select-hard = レベル10以上の譜面を選んだときに、プレイヤーにとっての難しさがまだわからない場合に再生します。
studio-when-select-general = それ以外の譜面を選んだときに再生します。
studio-when-select-chasing = 過去30日間に3回以上プレイし、直近3回で記録が伸びていない譜面を選んだときに、次の評価まであと少しか、プレイヤーにとってほどよい背伸びの譜面であれば再生します。
studio-when-select-favorite = お気に入りの曲の譜面を選んだときに、上のセリフが当てはまらなければ再生します。
studio-when-select-stretch = DDIのルールで、プレイヤー自身のプレイから見て、楽にこなせる難しさより上の譜面を選んだときに、上の2つが当てはまらなければ再生します。
studio-when-select-comfortable = DDIのルールで、プレイヤー自身のプレイから見て、楽にこなせる範囲に十分収まる譜面を選んだときに、上の3つが当てはまらなければ再生します。
studio-when-battle-match-begin = 対戦の最初のステージが始まるときに、「準備」の代わりに再生します。
studio-when-battle-stage-begin = 2つ目以降のステージが始まるときに、「準備」の代わりに再生します。
studio-when-battle-final-stage = 対戦の最後のステージ（曲数を決めた対戦の最後のステージ、またはオープンな対戦で最後の曲にした曲）が始まるときに、「準備」の代わりに再生します。
studio-when-battle-life-critical = プレイヤーのライフが尽きそうになったとき、1ステージに1回再生します。
studio-when-battle-attack-incoming = プレイヤーへの攻撃が決まったときに、ショックが見える前に再生します。
studio-when-battle-attack-launched = プレイヤーのパワーがたまり、自分の攻撃を発動したときに再生します。
studio-when-battle-step-up = プレイヤーが難しい譜面に上がり、その譜面のノーツが始まるときに再生します。
studio-when-battle-step-down = プレイヤーがやさしい譜面に下がり、その譜面のノーツが始まるときに再生します。
studio-when-battle-survivors = ステージに残っているプレイヤーが{ $count }人になったときに再生します。
studio-when-battle-eliminated = プレイヤーのライフが尽き、ステージからアウトになったときに再生します。
studio-when-battle-stage-won = パックに「最後のひとり」と「ステージ：1位」がないとき、その代わりに再生します。
studio-when-battle-stage-not-won = パックに「ステージ：2位」「ステージ：3位」「ステージ：4位以下」がないとき、その代わりに再生します。
studio-when-battle-stage-drawn = パックに「ステージ：1位タイ」と「ステージ：1位」がないとき、その代わりに再生します。
studio-when-battle-song-finished = 今は再生しません。勝者のプレイの終わりには、そのプレイの結果を伝えます。
studio-when-battle-match-won = パックに「対戦：1位」がないとき、その代わりに再生します。
studio-when-battle-match-not-won = パックに「対戦：2位」「対戦：3位」「対戦：4位以下」がないとき、その代わりに再生します。
studio-when-battle-match-drawn = パックに「対戦：1位タイ」と「対戦：1位」がないとき、その代わりに再生します。
studio-when-battle-last-one-standing = 曲の途中で、ステージのほかのプレイヤーが全員アウトになったときに再生します。2人のステージをノックアウトで勝ったときは、代わりに「マーク：ノックアウト」を再生します。ただし、プレイの終わりにすでに再生していれば、もう再生しません。どちらのあとも、プレイヤー自身のプレイの終わりには、FULL COMBOなどのランプは再生しますが、「クリア」とマークは再生しません。
studio-when-battle-stage-first = ステージのリザルトで、ポイントが入るときに、プレイヤーがひとりで1位なら再生します。
studio-when-battle-stage-first-shared = ステージのリザルトで、ポイントが入るときに、プレイヤーが1位を分け合ったなら再生します。
studio-when-battle-stage-second = ステージのリザルトで、ポイントが入るときに、プレイヤーが2位なら再生します。
studio-when-battle-stage-third = ステージのリザルトで、ポイントが入るときに、プレイヤーが3位なら再生します。
studio-when-battle-stage-placed = ステージのリザルトで、ポイントが入るときに、プレイヤーが4位以下なら再生します。
studio-when-battle-standings-lead = ステージのリザルトで、対戦の順位が動くときに、プレイヤーがトップに立ったら再生します。対戦の最初と最後のステージでは再生しません。
studio-when-battle-standings-up = ステージのリザルトで、対戦の順位が動くときに、プレイヤーの順位が上がったら（トップ以外）再生します。対戦の最初と最後のステージでは再生しません。
studio-when-battle-standings-down = ステージのリザルトで、対戦の順位が動くときに、プレイヤーの順位が下がったら再生します。対戦の最初と最後のステージでは再生しません。
studio-when-battle-match-first = 対戦の最後のステージのリザルトで、順位が動くときに、プレイヤーが対戦でひとり1位なら再生します。
studio-when-battle-match-first-shared = 対戦の最後のステージのリザルトで、順位が動くときに、プレイヤーが対戦の1位を分け合ったなら再生します。
studio-when-battle-match-second = 対戦の最後のステージのリザルトで、順位が動くときに、プレイヤーが対戦で2位なら再生します。
studio-when-battle-match-third = 対戦の最後のステージのリザルトで、順位が動くときに、プレイヤーが対戦で3位なら再生します。
studio-when-battle-match-placed = 対戦の最後のステージのリザルトで、順位が動くときに、プレイヤーが対戦で4位以下なら再生します。
studio-when-battle-mark-knockout = ステージでのプレイの終わりに「クリア」を再生するとき（ランプのないクリア、またはABSOLUTE DITO）、その代わりに再生します。プレイヤーが送った攻撃がまだ続いている間に、その相手がアウトになったときです。いちばん上のマークです。また、2人のステージで、そのノックアウトによって曲の途中で勝ちが決まったときは、「最後のひとり」の代わりに再生します。ただし、プレイの終わりにすでに再生していれば、もう再生しません。
studio-when-battle-mark-climbed-back = 上のマークと同じく、それより上のマークがないときに再生します。適応譜面で、プレイヤーが一度ステップダウンし、そのあとステップアップして、始めた譜面と同じか、より難しい譜面で終わったときです。
studio-when-battle-mark-every-shock-dodged = 上のマークと同じく、それより上のマークがないときに再生します。プレイヤーのフィールドにショックが届き、ひとつも踏まなかったときです。
studio-when-battle-mark-never-in-trouble = 上のマークと同じく、それより上のマークがないときに再生します。プレイヤーのフィールドに攻撃が届き、残りのショックがなくなるまで、ライフが一度も半分を下回らなかったときです。

studio-line-folder = フォルダー：{ $folder }

studio-recordings-heading = 自分の録音
studio-examples-heading = 例

studio-example = 「{ $words }」

studio-missing-instead = まだありません。代わりに「{ $line }」が再生されます。

studio-missing-next-line = まだありません。代わりにリザルトの次のセリフが再生されます。
studio-missing-silent = まだ録音がないため、この場面では何も再生されません。
studio-missing-select-other = まだありません。代わりにその譜面のほかのコメント（「新しい譜面」「もう一度」「難しい譜面」「ほかの譜面」のいずれか）が再生されます。
studio-missing-shown = まだありません。その場面は画面に表示されるだけです。

studio-opening-long = 「準備」と「スタート」を合わせると{ $seconds }秒かかります。最初のノーツがそれより早い曲では「スタート」だけを言います。

studio-add-recording = { -studio-button-add-recording }…

studio-add-text = セリフの文を追加

studio-add-text-recording = このセリフの録音を追加…

studio-words-hint = セリフの内容

studio-remove-combo = このセリフを外す

studio-add-combo = コンボのセリフを追加…
studio-add-combo-help = 独自の数え方をするパック（64、128、256…）向け：コンボがその数になったときにセリフを再生します。

studio-combo-title = コンボのセリフを追加
studio-combo-note = セリフを再生するコンボ数（1以上の整数）。

studio-combo-not-a-count = 1以上の整数を入力してください。

studio-combo-listed = { $count }コンボのセリフはもうあります。

studio-take = { $file } · { $seconds }秒

studio-take-unplayable = { $file } · 再生できません

studio-take-reading = { $file } · 読み込み中…

studio-take-move = 移動…

studio-take-which-line = { -studio-button-which-line }

studio-take-remove = 削除

studio-note-unreadable = このファイルはここでは再生できません（{ $error }）。

studio-note-clipped = 大きすぎる音で録音されています。ピークで音が割れます。

studio-note-too-long = 録音が{ $seconds }秒あるため、次の場面に重なります（{ $limit }秒まで）。

studio-line-class = { $class ->
    [opening] 開始のセリフ：プレイの始まりに再生し、途中で止められることはありません。
    [urgent] 緊急のセリフ：再生中のイベントや一言を止めて再生し、それ以外は終わるのを待ちます。
    [outcome] 結果のセリフ：再生中の一言を止めて再生し、それ以外は終わるまで待ちます。
    [event] イベントのセリフ：再生中のセリフが終わるのを待ち、待ちすぎると再生しません。
   *[remark] 一言：イベントや一言が終わるのを待ち、緊急や結果のセリフの後ろでは再生しません。
}

studio-line-class-yours = { $class ->
    [urgent] パックのスクリプトで緊急のセリフになっています。
    [outcome] パックのスクリプトで結果のセリフになっています。
    [event] パックのスクリプトでイベントのセリフになっています。
   *[remark] パックのスクリプトで一言になっています。
}

studio-line-sense = { $sense ->
    [praise] ほめ言葉として再生します。再生中にミスがあるとツッコミが入ります。
    [done] 抜けきった箇所へのほめ言葉として再生します。そのあとミスがあっても抜けたことは変わらないので、ツッコミは入りません。
    [bad_news] 悪い知らせとして再生します。
   *[neutral] ほめ言葉でも悪い知らせでもないものとして再生します。
}

studio-line-sense-yours = { $sense ->
    [praise] パックのスクリプトで、ほめ言葉として再生します。
    [bad_news] パックのスクリプトで、悪い知らせとして再生します。
   *[neutral] パックのスクリプトで、ほめ言葉でも悪い知らせでもないものとして再生します。
}

studio-line-class-moment = { $class ->
    [opening] パックで選んだ扱いです。本来は開始のセリフです。
    [urgent] パックで選んだ扱いです。本来は緊急のセリフです。
    [outcome] パックで選んだ扱いです。本来は結果のセリフです。
    [event] パックで選んだ扱いです。本来はイベントのセリフです。
   *[remark] パックで選んだ扱いです。本来は一言です。
}

studio-line-sense-moment = { $sense ->
    [praise] パックで選んだ扱いです。本来はほめ言葉として再生します。
    [bad_news] パックで選んだ扱いです。本来は悪い知らせとして再生します。
   *[neutral] パックで選んだ扱いです。本来はほめ言葉でも悪い知らせでもないものとして再生します。
}

studio-take-sense = { $sense ->
    [praise] この録音は、ほめ言葉として再生します。
    [bad_news] この録音は、悪い知らせとして再生します。
   *[neutral] この録音は、ほめ言葉でも悪い知らせでもないものとして再生します。
}

studio-take-conditions = パックのスクリプトで決めた場面でだけ再生します。

studio-choose-class = { $class ->
    [urgent] 種類：緊急のセリフ
    [outcome] 種類：結果のセリフ
    [event] 種類：イベントのセリフ
    [remark] 種類：一言
   *[moment] 種類：本来どおり
}

studio-choose-sense = { $sense ->
    [praise] 扱い：ほめ言葉
    [bad_news] 扱い：悪い知らせ
    [neutral] 扱い：ほめ言葉でも悪い知らせでもない
   *[moment] 扱い：本来どおり
}

studio-class-title = { $line }：セリフの種類

studio-class-note = { $class ->
    [opening] 本来は開始のセリフです。選んだ内容はパックのスクリプトに書き込まれます。
    [urgent] 本来は緊急のセリフです。選んだ内容はパックのスクリプトに書き込まれます。
    [outcome] 本来は結果のセリフです。選んだ内容はパックのスクリプトに書き込まれます。
    [event] 本来はイベントのセリフです。選んだ内容はパックのスクリプトに書き込まれます。
   *[remark] 本来は一言です。選んだ内容はパックのスクリプトに書き込まれます。
}

studio-class-choice = { $class ->
    [urgent] 緊急のセリフ
    [outcome] 結果のセリフ
    [event] イベントのセリフ
    [remark] 一言
   *[moment] 本来どおり
}

studio-class-choice-chosen = { $class ->
    [urgent] ● 緊急のセリフ
    [outcome] ● 結果のセリフ
    [event] ● イベントのセリフ
    [remark] ● 一言
   *[moment] ● 本来どおり
}

studio-sense-title = { $line }：扱い

studio-sense-note = { $sense ->
    [praise] 本来はほめ言葉です。選んだ内容はパックのスクリプトに書き込まれます。
    [bad_news] 本来は悪い知らせです。選んだ内容はパックのスクリプトに書き込まれます。
   *[neutral] 本来はどちらでもありません。選んだ内容はパックのスクリプトに書き込まれます。
}

studio-sense-choice = { $sense ->
    [praise] ほめ言葉
    [bad_news] 悪い知らせ
    [neutral] ほめ言葉でも悪い知らせでもない
   *[moment] 本来どおり
}

studio-sense-choice-chosen = { $sense ->
    [praise] ● ほめ言葉
    [bad_news] ● 悪い知らせ
    [neutral] ● ほめ言葉でも悪い知らせでもない
   *[moment] ● 本来どおり
}

studio-take-sense-choice = { $sense ->
    [praise] 扱い：ほめ言葉
    [bad_news] 扱い：悪い知らせ
    [neutral] 扱い：どちらでもない
   *[line] 扱い：セリフどおり
}

studio-take-sense-choice-chosen = { $sense ->
    [praise] ● 扱い：ほめ言葉
    [bad_news] ● 扱い：悪い知らせ
    [neutral] ● 扱い：どちらでもない
   *[line] ● 扱い：セリフどおり
}

studio-warn-class-lower = 本来より優先度が低くなっています。割り込むはずの場面で待つことになり、再生されないこともあります。

studio-warn-class-higher = 本来より優先度が高くなっています。待つはずのセリフを途中で止めます。遅すぎる場合は、やはり再生しません。

studio-warn-sense = { $change ->
    [retort] 再生中にミスがあると、ツッコミが入ってこのセリフを止めるようになります。
    [no-retort] 再生中にミスがあっても、ツッコミが入らなくなります。
    [done] プレイでは何も変わりません。このセリフのあとのミスでツッコミが入ることはありません。
   *[same] プレイでは何も変わりません。ツッコミが入るのはほめ言葉のときだけです。
}

studio-warn-long-urgent = 緊急のセリフとしては長めです（{ $seconds }秒、{ $limit }秒まで）。再生中に来たセリフは、終わるのを待つか、再生されません。

studio-warn-taken-twice = { $differ ->
    [tags] パックはこのセリフに{ $file }を2回使っていて、タグが違います。ゲームではそれぞれ別の録音として再生します。下書きには1つの録音として残し、両方のタグを付けます。
    [when] パックはこのセリフに{ $file }を2回使っていて、再生する場面が違います。ゲームではそれぞれ別の録音として再生します。下書きには1つの録音として残し、場面と扱いはそれぞれ最初に決めたものを使います。
    [sense] パックはこのセリフに{ $file }を2回使っていて、扱いが違います。ゲームではそれぞれ別の録音として再生します。下書きには1つの録音として残し、場面と扱いはそれぞれ最初に決めたものを使います。
    [tags-when] パックはこのセリフに{ $file }を2回使っていて、タグと再生する場面が違います。ゲームではそれぞれ別の録音として再生します。下書きには1つの録音として残し、場面と扱いはそれぞれ最初に決めたものを使います。
    [tags-sense] パックはこのセリフに{ $file }を2回使っていて、タグと扱いが違います。ゲームではそれぞれ別の録音として再生します。下書きには1つの録音として残し、場面と扱いはそれぞれ最初に決めたものを使います。
    [when-sense] パックはこのセリフに{ $file }を2回使っていて、再生する場面と扱いが違います。ゲームではそれぞれ別の録音として再生します。下書きには1つの録音として残し、場面と扱いはそれぞれ最初に決めたものを使います。
   *[all] パックはこのセリフに{ $file }を2回使っていて、タグ、再生する場面、扱いが違います。ゲームではそれぞれ別の録音として再生します。下書きには1つの録音として残し、場面と扱いはそれぞれ最初に決めたものを使います。
}

studio-warn-reaches-landing = { $seconds }秒あるため、リザルトの評価がいちばん早く出るとき（プレイ終了の{ $landing }秒後）にも、まだ再生中です。評価のセリフはこれを待つか、長すぎる場合は途中で止めます。

studio-tidied-as-recorded = 録音のまま
studio-tidied-nothing = 整える：変更なし

studio-tidied = { $change ->
    [cut] 整えました：無音を{ $seconds }秒カット
    [louder] 整えました：{ $db } dB大きく
    [quieter] 整えました：{ $db } dB小さく
    [cut-louder] 整えました：無音を{ $seconds }秒カット、{ $db } dB大きく
   *[cut-quieter] 整えました：無音を{ $seconds }秒カット、{ $db } dB小さく
}

studio-picker-title = どのセリフですか？

studio-picker-unsorted = 未分類

studio-picker-line-select = { $line } · 選曲画面

studio-picker-line-play = { $line } · プレイ中

studio-picker-line-results = { $line } · リザルト画面
studio-picker-line-battle = { $line } · バトル

studio-picker-note = セリフを選んでいる間、「{ $file }」を再生します。

studio-why-opening = 「{ $line }」が先に流れます。プレイはこのセリフで始まります。
studio-why-comment = 「{ $line }」が先に流れます。しばらく何も言っていないと、アナウンサーがコメントします。
studio-why-combo = 「{ $line }」が先に流れます。途中でそのコンボに達しました。
studio-why-on-the-way = 「{ $line }」が先に流れます。ゲームが途中で言うセリフです。
studio-why-in-its-place = 「{ $asked }」はまだ録音がありません。代わりに「{ $line }」が流れます。

studio-status-adding = ファイルを{ $count }個追加しています…

studio-status-added = 録音を{ $added }件追加しました。{ $passed ->
    [0] {""}
   *[other] 音声ではない{ $passed }個のファイルは無視しました。
}

studio-status-draft-unkept = 下書きを保存できませんでした：{ $error }

studio-status-export-stale = パックの作成中に下書きが変更されました。もう一度書き出してください。

studio-status-added-some = 録音を{ $added }件追加しました。{ $left }件は追加しませんでした。録音は1件{ $take } MBまで、下書きは{ $files }件・{ $megabytes } MBまでです。

studio-status-added-unkept = 録音を{ $added }件追加しました。{ $passed ->
    [0] {""}
   *[other] 音声ではない{ $passed }個のファイルは無視しました。
}{ $platform ->
    [web] ブラウザーに保存できませんでした：{ $error }
   *[desktop] 保存できませんでした：{ $error }
}

studio-status-files-unreadable = ファイルを読み込めませんでした：{ $error }

studio-status-draft-unreadable = 下書きを読み込めませんでした：{ $error }

studio-status-draft-set-aside = 下書きを読み込めませんでした（{ $error }）。{ $file }として残してあります。これは新しい下書きです。

studio-status-no-decoder = このブラウザーでは音声をデコードできません。

studio-status-no-sound = 音を出せません：{ $error }

studio-status-unplayable = 再生できませんでした：{ $error }

studio-status-example-unplayable = 例を再生できませんでした：{ $error }

studio-status-example-unreadable = 例を読み込めませんでした：{ $error }

studio-status-exporting = パックを作っています…

studio-status-exported = 「{ $file }」ができました（音声ファイル{ $count }個）。「{ $file }を保存」でダウンロードできます。

studio-status-not-exported = パックを作れませんでした：{ $error }

studio-status-saved = { $platform ->
    [web] { $file }をダウンロードに保存しました。
   *[desktop] { $file }を保存しました。
}

studio-status-not-saved = パックを保存できませんでした。

studio-status-using = ゲームに追加しています…

studio-status-used = { $name }をゲームに追加しました。設定の「サウンド」→「アナウンサー」で選べます。

studio-status-not-used = 追加できませんでした：{ $error }

studio-status-unread = 作成したパックを、ゲームが作ったとおりに読み込めませんでした（{ $error }）。これはスタジオの不具合で、操作の誤りではありません。何も保存されていません。報告をお願いします。

studio-status-no-select = 選曲画面を表示できませんでした。
studio-status-no-results = リザルトを表示できませんでした。
studio-status-no-play = プレイを用意できませんでした。

studio-status-heard-nothing = ゲーム内では何も再生されませんでした。

studio-status-heard-nothing-cheer = ゲーム内では何も再生されませんでした。声援はAA以上の評価のリザルトのセリフに続きますが、それらのセリフはまだ録音されていません。

studio-status-heard = ゲーム内で「{ $line }」を再生しました。

studio-status-heard-two = ゲーム内で「{ $first }」、続いて「{ $then }」を再生しました。

studio-status-heard-example = ゲーム内で{ $pack }の例「{ $line }」を再生しました。

studio-status-heard-example-two = ゲーム内で{ $pack }の例「{ $first }」、続いて「{ $then }」を再生しました。

studio-status-heard-with = ゲーム内で「{ $line }」ほか{ $others }件のセリフを再生しました。

studio-status-heard-example-with = ゲーム内で{ $pack }の例「{ $line }」ほか{ $others }件のセリフを再生しました。

studio-stage-kicker = ゲーム内

studio-stage-line = 「{ $line }」

studio-stage-voice-recording = 自分の録音

studio-stage-voice-example = { $pack }の例

studio-stage-back = スタジオに戻る

studio-stage-said = ［{ $line }］

studio-caption-start = スタートメニュー：フリープレイを選びます。
studio-caption-select-intro = 選曲画面が表示されます。
studio-caption-select-new = 一度もプレイしていない（ベストのない）譜面を選びます。
studio-caption-select-hard = 以前プレイした、レベル10以上の譜面を選びます。
studio-caption-select-repeat = このセッション中にプレイした譜面を選びます。
studio-caption-select-general = 以前プレイした、レベル10未満の譜面を選びます。
studio-caption-select-chasing = 最近3回プレイし、ベストが次の評価に近い譜面を選びます。
studio-caption-select-favorite = お気に入りの曲の譜面を選びます。
studio-caption-select-stretch = DDIのルールで、楽にこなせる難しさより上の譜面を選びます。
studio-caption-select-comfortable = DDIのルールで、楽にこなせる範囲に十分収まる譜面を選びます。
studio-caption-quit = プレイヤーが曲の途中で中断します。
studio-caption-first-clear = プレイのあと：譜面を初めてクリアしました。

studio-caption-new-record = プレイ後：{ $score }。この譜面の自己ベストを更新しました。

studio-caption-full-combo-best = フルコンボ：すべてのノーツが{ $judgment }です。

studio-caption-full-combo = フルコンボ：すべてのノーツが{ $judgment }以上です。

studio-caption-failed = ライフが尽きて、曲に失敗します。

studio-caption-graded = 評価{ $grade }のプレイです。

studio-caption-cheer = 評価{ $grade }のプレイです。リザルトのセリフのあとに声援が続きます。

studio-caption-cheer-record = 評価{ $grade }で自己ベストを更新しました。リザルトのセリフのあとに声援が続きます。

studio-caption-cheer-first-clear = 評価{ $grade }で初めてクリアしました。リザルトのセリフのあとに声援が続きます。

studio-caption-play-begins = 最初のノーツの数秒前からプレイが始まります。
studio-caption-first-note = 最初のノーツの直前からプレイが始まります。
studio-caption-restart = プレイヤーが曲をリスタートします（Rを2回）。
studio-caption-full-life = ライフ満タンのままプレイが続きます。
studio-caption-below-full = ライフが満タンより少ないままプレイが続きます。
studio-caption-danger = ライフが危険な状態のままプレイが続きます。
studio-caption-remark-rough = DDIのルールで、ずれたステップの多いままプレイが続きます。
studio-caption-remark-even = DDIのルールで、まずまずのステップのままプレイが続きます。
studio-caption-remark-strong = DDIのルールで、とても良いステップのままプレイが続きます。
studio-caption-remark-on-fire = DDIのルールで、ほぼすべてぴったりのステップのままプレイが続きます。
studio-caption-battery = バッテリーゲージでプレイが続きます。
studio-caption-combo = コンボが{ $count }に達します。
studio-caption-combo-past = コンボが1000を超えて{ $count }に達します。
studio-caption-combo-broken = 50を超えるコンボが途切れます。
studio-caption-life-lost = バッテリーゲージのライフがひとつ減ります。
studio-caption-last-life = バッテリーゲージのライフが残りひとつになります。
studio-caption-comeback = ライフが尽きかけてから半分より上まで戻り、そのまま保ちます。
studio-caption-retort = コンボが区切りの数に達し、それを言っている間にステップをミスします。
studio-caption-spot-clean = プレイヤーのプレイでミスが続いている箇所を、ミスなく抜けます。
studio-caption-spot-clean-first = これまで一度もミスなく抜けられなかった箇所を、ミスなく抜けます。
studio-caption-spot-ahead = プレイヤーのプレイでミスが続いている箇所が近づきます。
studio-caption-ends-full-combo-best = フルコンボで曲が終わります：すべてのノーツが{ $judgment }です。
studio-caption-ends-full-combo = フルコンボで曲が終わります：すべてのノーツが{ $judgment }以上です。
studio-caption-cleared = 最後のノーツが判定され、曲をクリアします。

# Variables:
#   $state (String) - "on" or "off"
studio-stadium = { $state ->
    [on] スタジアム効果：オン
   *[off] スタジアム効果：オフ
}

studio-stadium-description = 録音にスタジアムのマイクの音色、エコーと残響を加え、音量をそろえます。試聴と書き出しに反映されます。
