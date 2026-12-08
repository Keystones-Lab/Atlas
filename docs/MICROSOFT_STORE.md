# Publishing Hunch on the Microsoft Store

Hunch is submitted as an **EXE app**: the Store links to the installer hosted on GitHub Releases. This follows the [Tauri Microsoft Store guide](https://v2.tauri.app/distribute/microsoft-store/).

## Status

| Requirement | Status |
|---|---|
| Offline installer that bundles WebView2 | Done: `src-tauri/tauri.microsoftstore.conf.json`. The Release workflow uploads it as `Hunch_<version>_x64_offline-setup.exe`. |
| Installs silently | Done: the NSIS installer supports `/S`. |
| Publisher differs from the product name | Done: `bundle.publisher` is `Ayuussshhh`. Change it to your Partner Center publisher display name. |
| Privacy policy URL | Done: the website's `/privacy` page. |
| Versioned, permanent installer URL | Done: GitHub release asset URLs include the version. |
| **Installer is code-signed** | **To do.** See step 3. |
| **App keeps itself up to date** | **To do.** See step 4. |

## Steps

### 1. Register

Sign up at [Partner Center](https://partner.microsoft.com/dashboard/registration) as an individual developer, which is free. Then choose **New product → EXE or MSI app** and reserve the name **Hunch**. If it is taken, try "Hunch File Search" and use the same name as `productName` in `tauri.conf.json`.

### 2. App identifier

Done: `identifier` is `io.github.ayuussshhh.hunch`. Windows uses it for the data folder, so don't change it after the first public release, or everyone's index will reset. Hunch imports the index from older builds (identifier `com.hp.files`) on first launch.

### 3. Sign the installer

The Store requires installers signed with a certificate trusted by Windows. The two usual options are:

- **Azure Trusted Signing**: the cheapest, at about US$10 a month, and it works from GitHub Actions. It needs an identity check.
- An **OV/EV code-signing certificate** from a certificate authority, at around US$200–400 a year.

Follow [Tauri's Windows code signing guide](https://v2.tauri.app/distribute/sign/windows/) and add the signing step to `.github/workflows/release.yml`. Signing also stops the SmartScreen "unknown publisher" warning for people who download from the website.

### 4. Add auto-update

The Store requires EXE apps to update themselves. Add the [Tauri updater plugin](https://v2.tauri.app/plugin/updater/):

1. Generate a key pair once with `npm run tauri signer generate -- -w ~/.tauri/atlas.key`. Keep the private key secret and backed up. Losing it means installed copies can never update again.
2. Add the private key and its password as the repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
3. Put the public key in `plugins.updater.pubkey` in `tauri.conf.json`, set the endpoint to `https://github.com/Ayuussshhh/Hunch_working/releases/latest/download/latest.json`, and set `bundle.createUpdaterArtifacts` to `true`.
4. Make the Release workflow also upload `latest.json` and the `.sig` files.

### 5. Submit

In Partner Center:

- **Package URL:** `https://github.com/Ayuussshhh/Hunch_working/releases/download/v<version>/Hunch_<version>_x64_offline-setup.exe`
- **Installer parameters:** `/S`
- **Architecture:** x64
- **Privacy policy:** your website's `/privacy` page
- **Screenshots:** at least one at 1366×768 or larger. Spotlight with a meaning match, and the dashboard while indexing, work well.
- **Description:** reuse the website's hero text and feature list.

Microsoft's review usually takes a few business days. Once the app is live, put its Store ID in the website's `MS_STORE_ID` setting so the "Get it from Microsoft" button appears.

## For each new version

Tag and publish the release as usual, then in Partner Center create a new submission with the new versioned Package URL.
