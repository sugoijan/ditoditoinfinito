## Shared by the screens.

# The game's name. Never translated.
-game-name = Dito Dito Infinito

common-game-name = { -game-name }

common-hint-move = { $keys } 移動

common-hint-choose = { $keys } 決定

common-back = 戻る

common-cancel = キャンセル

common-close = 閉じる
common-done = 完了

common-ok = OK

common-more = その他

common-on = オン
common-off = オフ

common-save = 保存

common-reset = リセット

common-open = 開く

common-copy = コピー

common-calibrate = 調整

common-copy-refused = テキストをコピーできませんでした。

common-style-dance-single = シングル
common-style-dance-solo = ソロ
common-style-dance-double = ダブル
common-style-techno-single8 = Techno 8パネル
common-style-pump-single = Pumpシングル
common-style-pump-halfdouble = Pumpハーフダブル
common-style-pump-double = Pumpダブル

common-style-danoni = { $mode }key

common-style-lanes = { $count }レーン

common-lane-left = 左
common-lane-up-left = 左上
common-lane-up = 上
common-lane-up-right = 右上
common-lane-right = 右
common-lane-down-right = 右下
common-lane-down = 下
common-lane-down-left = 左下

common-lane-center = 中央

common-lane-onigiri = おにぎり

common-lane-giko = ギコ
common-lane-iyo = イヨウ

common-lane-on-pad = { $lane }（パッド{ $pad }）

## サイズ。

common-size-b = { $amount } B

common-size-kb = { $tenths ->
    [yes] { NUMBER($amount, minimumFractionDigits: 1) } kB
   *[no] { $amount } kB
}

common-size-mb = { $tenths ->
    [yes] { NUMBER($amount, minimumFractionDigits: 1) } MB
   *[no] { $amount } MB
}

common-size-gb = { $tenths ->
    [yes] { NUMBER($amount, minimumFractionDigits: 1) } GB
   *[no] { $amount } GB
}
