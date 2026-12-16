# Changelog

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
