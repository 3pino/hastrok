# Hastrok

最終更新: v0.0.2-beta.10

起動してすぐ手書きできるメモアプリです（[3pino Works](https://github.com/3pino/works)）。対応は Android・Windows・Linux です。

メモは、Obsidian の Vault などのフォルダに [Markdown のファイル](docs/format.md)として保存します。Obsidian でメモを開いても、手書きは表示されません。編集ビューには線のデータが文字で表示され、閲覧ビューには表示されません。データの部分は書き換えないでください。

## できること

- ペンで書き、線ごとに消せます。画面は、指か、マウスのホイールか中ボタンのドラッグで移動します。
- 拡大率は画面の上で変えます。指 2 本や、Ctrl とホイールでも変わります。拡大率の数字を押すと、方眼と背景を選べます。暗い背景では、線は明るさのみ反転して表示します。
- ペンのボタンを押しながら画面に触れて、そのまま離すと、ペンと消しゴムが切り替わります。
- Lenovo Tab Pen Plus では、画面に触れずにボタンを 1 回押しても、切り替わります。
- 触れた所には、太さ・色のポップアップが出ます。上に動かして離すと太さ、右に動かして離すと色が決まります。左か下で離した場合は、押して選びます。
- 同じ操作はマウスの右ボタンでもできます。ポップアップは右上の丸いボタンでも開きます。ボタンやポップアップから指を滑らせて離すと、離した所のものを選べます。
- ポップアップの右端のパレットで、色を追加・編集・削除できます。色は OKLCH の L・C・H で指定します。
- メモはフォルダで整理できます。削除したものは、保存先の `.trash` に移ります。メモ以外のファイルがあるフォルダは、変更できません。
- 一覧の名前をタップすると、名前を変更できます。
- 一番上の一覧の「メモの保存先」で、新しいメモの保存先を開けます。
- メモとフォルダは、ドラッグしてフォルダに移せます。指とペンは、長押ししてから動かします。戻るボタンに重ねて離すと、1 つ上のフォルダに移ります。
- アプリのアイコンから、新しい白紙と前回のメモを開けます。Android は長押し、PC は右クリックです。
- 見た目は、[テーマ](https://github.com/3pino/works/blob/main/docs/themes.md)で変えられます。Android は Pinohub が必要です。

## 入手

[Pinohub](https://github.com/3pino/pinohub) の「アプリ」で、インストールと更新をします。ファイルは[リリース](https://github.com/3pino/hastrok/releases)にもあります。

| デバイス | ファイル |
| --- | --- |
| Android（arm64、8.0 以降） | `hastrok_*_android-arm64.apk` |
| Windows | `hastrok_*_x64-setup.exe` |
| Linux（Ubuntu 26.04 以降） | `hastrok_*_amd64.deb` |

ベータ版は、Pinohub の「ベータ版」をオンにして更新します。アプリの「設定」の「アップデートを確認」には出ません。

## 使い方

1. 「Vault のフォルダを選択」で、保存先を決めます。Android は先に、[Shizuku](https://shizuku.rikka.app/) を開始して「修正」を押します。
2. 「新しい白紙」で書きます。線は、書くたびに保存します。

Lenovo Tab Pen Plus は、タブレットの設定の「クイックノート」をオフにしてください。

## 設定ファイル

新しいメモの保存先、背景、方眼、色は、`~/.3pino-works/hastrok/settings.jsonc` に保存します。Windows は `%USERPROFILE%\.3pino-works\hastrok\`、Android はアプリの中です。

## 開発

手順は [CONTRIBUTING.md](CONTRIBUTING.md)、作りは [development/design.md](development/design.md) にあります。

## ライセンス

MIT
