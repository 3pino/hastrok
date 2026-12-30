# 開発の手引き

最終更新: 未リリース

Hastrok の開発・確認の手順です。

## 構成

- `app/`: Tauri + Svelte の画面
- `app/src-tauri/`: デスクトップと Android の本体
- `app/testdata/`: 画面と本体の試験が読むメモの例
- [development/design.md](development/design.md): 保存と描画の作り
- 共通のルールとリリースの手順は [3pino/works](https://github.com/3pino/works) に従います。

## テスト・検査

```sh
git config core.hooksPath .githooks   # 一度だけ
npx --yes -p github:3pino/works#v0.28.1 check-docs
npx --yes -p github:3pino/works#v0.28.1 check-typos
npx --yes -p github:3pino/works#v0.28.1 check-pins --strict
npx --yes -p github:3pino/works#v0.28.1 release-version check
cd app && npm ci && npm run check && npm test
cd app/src-tauri && cargo test --lib && cargo clippy --all-targets
```

コンパイルを伴う検査は、プルリクエストと `main` への push で CI が動かします。

## 試用のビルド

`.github/workflows/prototype.yml` が、`.deb`・Windows のインストーラー・APK を作ります。

```sh
git tag prototype-5 && git push origin prototype-5   # プレリリースとして公開
gh workflow run prototype.yml                        # 成果物のみ
```

試用のビルドは正式版と別のアプリ「Hastrok 試作」です（`dev.hastrok.prototype`）。APK は試用の鍵（Secrets の `PROTOTYPE_KEYSTORE_*`）で署名します。
