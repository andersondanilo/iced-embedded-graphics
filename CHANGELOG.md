# Changelog

## [0.3.1](https://github.com/andersondanilo/iced-embedded-graphics/compare/v0.3.0...v0.3.1) (2026-12-20)


### Bug Fixes

* **input:** leave sideways drags on a drag-to-scroll keyboard to the parent ([142467b](https://github.com/andersondanilo/iced-embedded-graphics/commit/142467b3c0ffe835c61d5909c02dd79176812d05))

## [0.3.0](https://github.com/andersondanilo/iced-embedded-graphics/compare/v0.2.0...v0.3.0) (2026-12-19)


### Features

* use the FPU for float conversions where there is one ([2d17f70](https://github.com/andersondanilo/iced-embedded-graphics/commit/2d17f70f1d725d0de5bdaceaba29d6b873777bd6))


### Performance Improvements

* **examples:** format the thermostat temperatures as integers ([799c8b8](https://github.com/andersondanilo/iced-embedded-graphics/commit/799c8b86448672b350b4a6fc0ce39285b9ed2fbc))
* **extra-widgets:** record fixed-point paths and cache static shapes ([30fc3f8](https://github.com/andersondanilo/iced-embedded-graphics/commit/30fc3f8e383a6bda9f3f1ff4e763ccf9650662bb))
* record frames without emulated float math ([0e49326](https://github.com/andersondanilo/iced-embedded-graphics/commit/0e493260e90838762ccbe543ccab118858236271))

## [0.2.0](https://github.com/andersondanilo/iced-embedded-graphics/compare/v0.1.0...v0.2.0) (2026-12-17)


### ⚠ BREAKING CHANGES

* **extra-widgets:** chart::Style has a new labels field, and charts need a text renderer.
* **extra-widgets:** roller takes its options by value as any Borrow<[T]> (pass arrays or slices instead of references to arrays), Roller gains a type parameter for them, and the selected option is any Borrow<T>.
* **extra-widgets:** Arc and Gauge gain a value type parameter, Arc::step takes the value type, Gauge::format takes an f64, and arc::Status has a new Disabled variant.
* **extra-widgets:** the on-screen keyboard moved from `iced_embedded_graphics::keyboard` to `iced_embedded_graphics::extra_widgets::keyboard`; `Keyboard` and `keyboard` are also re-exported from `extra_widgets`.
* **deps:** the re-exported iced_nostd crates are now 0.2: Program::update returns Task<Message>; return Task::none() where it returned nothing.

### Features

* **examples:** add the round extra widgets tour ([8b96d95](https://github.com/andersondanilo/iced-embedded-graphics/commit/8b96d9500f239cd6d56c72070bc8cdae65493d10))
* **examples:** swipe between the pages of the extra widgets tour ([796ee99](https://github.com/andersondanilo/iced-embedded-graphics/commit/796ee998cf0482bea6fb798aefed9393f8be0ea5))
* **examples:** tour the clock, status icons, list, spinbox, toast and calendar ([3a60487](https://github.com/andersondanilo/iced-embedded-graphics/commit/3a60487814fd2772102127b5525ae16cf939696d))
* **extra-widgets:** add arc ([9c11983](https://github.com/andersondanilo/iced-embedded-graphics/commit/9c1198303b06298c51353c3f9ccba0162a773855))
* **extra-widgets:** add bar ([18a68b8](https://github.com/andersondanilo/iced-embedded-graphics/commit/18a68b8b78f8a0a08c4ffb1aee78210f16c304db))
* **extra-widgets:** add battery, wifi and signal indicators ([1cf9056](https://github.com/andersondanilo/iced-embedded-graphics/commit/1cf905626e9e4b4482647e38c393e66973dca22e))
* **extra-widgets:** add button matrix ([ae50bfe](https://github.com/andersondanilo/iced-embedded-graphics/commit/ae50bfe8d2091561ab9af9b1431d818a52133cf6))
* **extra-widgets:** add calendar ([cdddc41](https://github.com/andersondanilo/iced-embedded-graphics/commit/cdddc414da415b99d6cbfa3103717af27bc80047))
* **extra-widgets:** add chart ([c4c0a65](https://github.com/andersondanilo/iced-embedded-graphics/commit/c4c0a65303a8f929802d8f6633b11672bb4ee635))
* **extra-widgets:** add clock ([a021dfd](https://github.com/andersondanilo/iced-embedded-graphics/commit/a021dfd8c374458881c94bca0ce548d9b4c1cd66))
* **extra-widgets:** add gauge ([50e81e1](https://github.com/andersondanilo/iced-embedded-graphics/commit/50e81e137be2c0666d06beea2d8dd9add8f964c2))
* **extra-widgets:** add led ([86e4e91](https://github.com/andersondanilo/iced-embedded-graphics/commit/86e4e91b3ad48394cc700fa53535acf73e687f53))
* **extra-widgets:** add list ([d3a86ab](https://github.com/andersondanilo/iced-embedded-graphics/commit/d3a86abcfd113e52ce5ebe2e1d2c2f36c3283831))
* **extra-widgets:** add message box ([6699b21](https://github.com/andersondanilo/iced-embedded-graphics/commit/6699b21d1a27c95aa8e0c7379e7d38c2679f27dd))
* **extra-widgets:** add roller ([8908857](https://github.com/andersondanilo/iced-embedded-graphics/commit/8908857f78f65aac004f828498af26bc06ce9932))
* **extra-widgets:** add scale ([4bd6249](https://github.com/andersondanilo/iced-embedded-graphics/commit/4bd6249bb6034b8d2fdd26ee6959156826d2ef22))
* **extra-widgets:** add spinbox ([e5ff93e](https://github.com/andersondanilo/iced-embedded-graphics/commit/e5ff93e5fca70680d29560264276bc056dd65162))
* **extra-widgets:** add spinner ([e777c0c](https://github.com/andersondanilo/iced-embedded-graphics/commit/e777c0cd444ae9cd2d4308b4ead3fc2c40c36216))
* **extra-widgets:** add tab_view ([fbc51f0](https://github.com/andersondanilo/iced-embedded-graphics/commit/fbc51f08d47e274b3d6436f902d87c44762ec69f))
* **extra-widgets:** add the shape renderer trait and paths ([972d939](https://github.com/andersondanilo/iced-embedded-graphics/commit/972d939e3880851acb38c578b131db6ee6182039))
* **extra-widgets:** add tile view ([bd81e6f](https://github.com/andersondanilo/iced-embedded-graphics/commit/bd81e6fe07fee6a16b8b754f84d3358583666a1d))
* **extra-widgets:** add toast ([7b10bce](https://github.com/andersondanilo/iced-embedded-graphics/commit/7b10bce771006478b9aae8b6386e1d67a272f567))
* **extra-widgets:** label charts, mark their points and chart deques ([02fb313](https://github.com/andersondanilo/iced-embedded-graphics/commit/02fb31352a824508a407064c4765a415048e1696))
* **extra-widgets:** settle the roller and let its options wrap around ([c32338d](https://github.com/andersondanilo/iced-embedded-graphics/commit/c32338d48348853781ae835bcd2cddfc25417110))
* **extra-widgets:** take any number type in arc and gauge ([41473e9](https://github.com/andersondanilo/iced-embedded-graphics/commit/41473e9bf5f43e96c2f068b46dfd09b9defc8f7d))
* **fonts:** generate fonts of any TTF with only the characters used ([21fd1d8](https://github.com/andersondanilo/iced-embedded-graphics/commit/21fd1d84a3d86307339d0a1e84012125919b2309))


### Performance Improvements

* **raster:** draw each strip from the items that touch it ([9c1c9c2](https://github.com/andersondanilo/iced-embedded-graphics/commit/9c1c9c283ccff174fbc03435f68d730379ff85be))
* **raster:** scan polygons with an active edge list ([f9a09f8](https://github.com/andersondanilo/iced-embedded-graphics/commit/f9a09f8a778b6c941d2246091cd0169d4f0232db))
* **raster:** send only the changed columns of damaged strips ([66462c0](https://github.com/andersondanilo/iced-embedded-graphics/commit/66462c03598c9780a15ef3e22fd66cd219cd33f3))
* **raster:** speed up corners, polygons, text, images and damage hashing ([7cca36b](https://github.com/andersondanilo/iced-embedded-graphics/commit/7cca36bfe63b9e4e285797feddff13c20fb404f5))


### Code Refactoring

* **extra-widgets:** move the keyboard to extra_widgets ([2801652](https://github.com/andersondanilo/iced-embedded-graphics/commit/2801652835f553080928b6eb36b6e1ca88edfc8e))


### Build System

* **deps:** move to iced_nostd 0.2 with tasks and subscriptions ([fff1d1f](https://github.com/andersondanilo/iced-embedded-graphics/commit/fff1d1f2a3ab739992bbedae6814cfca40fa9ec4))

## 0.1.0 (2026-12-16)


### ⚠ BREAKING CHANGES

* **text:** FontProvider::resolve returns a Face instead of a &'static MonoFont; wrap existing fonts with Face::Mono or .into().

### Features

* **canvas:** implement geometry renderer ([3a19d3e](https://github.com/andersondanilo/iced-embedded-graphics/commit/3a19d3e1c2f646eca52e715f99e14c403717916e))
* **examples:** add a --scale option to the round simulator ([d8181c4](https://github.com/andersondanilo/iced-embedded-graphics/commit/d8181c492663b69ba5e1013e73a2bcaef3e50704))
* **examples:** add a round Wi-Fi setup demo with the keyboard ([2066656](https://github.com/andersondanilo/iced-embedded-graphics/commit/20666565429ba50630b6349dde8fc409721c86f1))
* **examples:** add ESP32-2424S012 firmware (GC9A01 + CST816D) ([4814c9e](https://github.com/andersondanilo/iced-embedded-graphics/commit/4814c9e4f82fc67b014e8e30ab769c67d79b7557))
* **examples:** add round thermostat UI and round simulator ([38ccab4](https://github.com/andersondanilo/iced-embedded-graphics/commit/38ccab44f3eed8579b019ac3b29c5e2e86e4d5b0))
* **examples:** add SDL simulator example ([6f8f92d](https://github.com/andersondanilo/iced-embedded-graphics/commit/6f8f92d5995e08940cabea49aecfaccbac501f63))
* **examples:** give the round thermostat a gradient background ([377aeb8](https://github.com/andersondanilo/iced-embedded-graphics/commit/377aeb87578f6898d15813ee76a342ba719f78f5))
* **examples:** list nearby networks in the Wi-Fi demo ([f138da8](https://github.com/andersondanilo/iced-embedded-graphics/commit/f138da8509f8f582f2eb1ae33e2fceb0e885bb63))
* **examples:** scroll the Wi-Fi form above the keyboard ([eb70946](https://github.com/andersondanilo/iced-embedded-graphics/commit/eb7094602c50b7af8bf081530a4565bc0064d9a2))
* **examples:** use the keyboard in the desktop simulator ([68bbb3b](https://github.com/andersondanilo/iced-embedded-graphics/commit/68bbb3b614d96bfcabdec2cf24cae33c602395ce))
* **fonts:** add EGF font generator and bundled Fira Sans ([83f8e69](https://github.com/andersondanilo/iced-embedded-graphics/commit/83f8e6999e2d4a2c5aa6de4926c110f15759eff6))
* **image:** support raw, BMP and QOI images ([7c5f911](https://github.com/andersondanilo/iced-embedded-graphics/commit/7c5f911dd28304f9222e4a619c88cc7483a05fc9))
* **input:** add a touch tracker for polled touch controllers ([3dd27e8](https://github.com/andersondanilo/iced-embedded-graphics/commit/3dd27e867c7ab085848045d307116656962f66cd))
* **input:** add an on-screen keyboard widget ([7bef6b1](https://github.com/andersondanilo/iced-embedded-graphics/commit/7bef6b1e4bb6a0c301ae4220b2950f03c1571ff6))
* **input:** add an opt-in drag to scroll with the keyboard hidden ([eea96c5](https://github.com/andersondanilo/iced-embedded-graphics/commit/eea96c59364eba401375e8373bf22b723f08a0c3))
* **input:** scroll the content by dragging while the keyboard is shown ([8f757ef](https://github.com/andersondanilo/iced-embedded-graphics/commit/8f757ef69baa069722cdb310a1f4773d50ccdffa))
* **quad:** dither gradients for the display format ([8a4a5fb](https://github.com/andersondanilo/iced-embedded-graphics/commit/8a4a5fb8f55ba822ab9d68332ccd1ba51259e77f))
* **quad:** draw linear gradient backgrounds ([55482b1](https://github.com/andersondanilo/iced-embedded-graphics/commit/55482b1993c2984daf82e766fe63b30e46e5d21f))
* **quad:** render quads with rounded corners and borders ([4966dc3](https://github.com/andersondanilo/iced-embedded-graphics/commit/4966dc380782317edf538e47f66a59bfc46e0f1e))
* **raster:** add display list, strip surface and alpha blending ([7370903](https://github.com/andersondanilo/iced-embedded-graphics/commit/73709033fa07002fc873ced0df6067d10379a555))
* **raster:** anti-alias rounded corners, canvas paths and icons ([c9f47cc](https://github.com/andersondanilo/iced-embedded-graphics/commit/c9f47cc3a63ac506b18177e33b78ebffde5751be))
* **raster:** fingerprint polygons per strip ([99649f4](https://github.com/andersondanilo/iced-embedded-graphics/commit/99649f4a9fe9216b7745549984ff7f1165affbb2))
* **raster:** present only damaged strips ([d218f2f](https://github.com/andersondanilo/iced-embedded-graphics/commit/d218f2ff80d47a8e8367558bcc64403dd06edfde))
* **text:** add backspace, shift and enter icons ([62e81e9](https://github.com/andersondanilo/iced-embedded-graphics/commit/62e81e9e90ab98024edcd7407cb7dbc105097aaf))
* **text:** add MonoFont paragraph layout and text rendering ([afc8888](https://github.com/andersondanilo/iced-embedded-graphics/commit/afc8888ed9bbb470af79b2750ec5ea299d802610))
* **text:** draw built-in icons as vector primitives ([565b115](https://github.com/andersondanilo/iced-embedded-graphics/commit/565b115df2214eb750c99f47886acb202119ef3a))
* **text:** use anti-aliased Fira Sans as the default font ([9e9aaef](https://github.com/andersondanilo/iced-embedded-graphics/commit/9e9aaef41f1491e1bb5b21cef0f1d500f71b7b5f))


### Performance Improvements

* **examples:** build the round gauge arc from stable vertices ([12fe462](https://github.com/andersondanilo/iced-embedded-graphics/commit/12fe46221d427415d2907aa12fd7b31f2093d729))
