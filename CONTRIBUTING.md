# 開発の手引き

最終更新: 未リリース

Hastrok の開発・確認の手順です。

## 構成

- `app/`: Tauri + Svelte の画面
- `app/src-tauri/`: デスクトップと Android の本体
- `app/src-tauri/plugins/ink/`: Android の書いている途中の線（[Jetpack Ink](https://developer.android.com/jetpack/androidx/releases/ink)）
- [development/prototype.md](development/prototype.md): 試作の中身と、測る値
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

## 試作のビルド

`.github/workflows/prototype.yml` が、`.deb` と APK を作ります。

```sh
git tag prototype-1 && git push origin prototype-1   # プレリリースとして公開
gh workflow run prototype.yml                        # 成果物のみ
```

試作は正式版と別のアプリです（`dev.hastrok.prototype`）。APK は試作用の鍵（Secrets の `PROTOTYPE_KEYSTORE_*`）で署名します。
