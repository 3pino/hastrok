# 開発の手引き

最終更新: v0.0.2-beta.10

Hastrok の開発・確認・リリースの手順です。利用の説明は [README.md](README.md) にあります。

## 構成

- `app/`: Tauri + Svelte の画面
- `app/src-tauri/`: デスクトップと Android の本体
- `app/testdata/`: 画面と本体の試験が読むメモの例
- [development/design.md](development/design.md): 保存と描画の作り
- 更新・テーマ・診断ログは、[3pino/tauri-kit](https://github.com/3pino/tauri-kit) のプラグインと [app-kit-web](https://github.com/3pino/app-kit-web) の画面を使います。
- 共通のルールとリリースの手順は [3pino/works](https://github.com/3pino/works) に従います。

## テスト・検査

```sh
git config core.hooksPath .githooks   # 一度だけ
npx --yes -p github:3pino/works#v0.29.9 check-docs
npx --yes -p github:3pino/works#v0.29.9 check-typos
npx --yes -p github:3pino/works#v0.29.9 check-pins --strict
npx --yes -p github:3pino/works#v0.29.9 check-app hastrok
npx --yes -p github:3pino/works#v0.29.9 release-version check
cd app && npm ci && npm run check && npm test
cd app/src-tauri && cargo test --lib && cargo clippy --all-targets
```

コンパイルを伴う検査とビルドは、プルリクエストと `main` への push で CI が動かします。

起動中のデスクトップ版は、`3pino-works dev hastrok` で画面を撮り、要素を読み、JavaScript を実行できます（[使い方](https://github.com/3pino/pinohub/blob/main/docs/dev-cli.md)）。

## リリース

```sh
npx --yes -p github:3pino/works#v0.29.9 release-version bump 0.0.1-beta.2
git commit -am "v0.0.1-beta.2" && git push
git tag -a v0.0.1-beta.2 -m "v0.0.1-beta.2" && git push origin v0.0.1-beta.2
```

タグの push で、[Release ワークフロー](.github/workflows/release.yml)が APK・`.deb`・Windows のインストーラーを作って公開します。`X.Y.Z-beta.N` はプレリリースになります。

## 署名の鍵

原本は `~/.config/hastrok-keys/`（持ち主のみ読める）にあり、同じものを GitHub の Secrets に置いています。

| 鍵 | 用途 | Secrets | 失うと |
| --- | --- | --- | --- |
| `android.jks`（`android.password`、別名 `hastrok`） | APK の署名 | `ANDROID_KEYSTORE_BASE64`・`ANDROID_KEYSTORE_PASSWORD` | 入れた Android のアプリを更新できない（入れ直し） |
| `updater.key`（`updater.password`） | デスクトップの更新の署名 | `TAURI_SIGNING_PRIVATE_KEY`・`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | 入れたデスクトップ版がアプリから更新できない（入れ直し） |

**このフォルダは必ずバックアップしてください。** リポジトリには入れません。
