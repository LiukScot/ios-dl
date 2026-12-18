# Building and testing

ios-dl is a SwiftUI app for iOS 26. The Xcode project is generated from
[project.yml](../project.yml) by [XcodeGen](https://github.com/yonaskolb/XcodeGen)
and is not committed.

## On a Mac

```bash
brew install xcodegen
xcodegen generate
open ios-dl.xcodeproj
```

Tests and unit coverage:

```bash
xcodebuild test -project ios-dl.xcodeproj -scheme ios-dl -destination 'platform=iOS Simulator,name=iPhone 17' -enableCodeCoverage YES -resultBundlePath build/tests.xcresult
xcrun xccov view --report --files-for-target ios-dl.app build/tests.xcresult
```

The unsigned IPA for sideloading:

```bash
bash scripts/build-unsigned-ipa.sh ios-dl.ipa
```

## Without a Mac

The CI workflow ([.github/workflows/ci.yml](../.github/workflows/ci.yml))
runs on every pull request and on `main`, on a hosted macOS runner:

- **Build the IPA** uploads `ios-dl.ipa` as the `ios-dl` artifact.
- **Test on the simulator** runs the unit tests (`Tests/`, Swift Testing)
  and the UI tests (`UITests/`), and prints the unit coverage.

The IPA is unsigned: the sideloading service signs it before it is
installed (ADR [0003](../adr/0003-sideloaded-unsigned-ipa.md)).
