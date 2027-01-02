# Changelog

Use this list to see what shipped in each release. A release label identifies a published build; a linked commit identifies its source change.
For example, a fix about imported values applies only to the supported cases described in the [Python guide](docs/python-contract.md).
An entry's technical shorthand is historical release wording. Read the [tutorial](TUTORIAL.md) for a first use and the [current status](docs/roadmap-status.md) for remaining work.

## [0.127.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.126.1...fun-refactor-v0.127.0) (2027-01-02)


### Features

* link Python constructors by class and reach special methods, overrides and properties through self ([#728](https://github.com/e6qu/fun-refactor/issues/728)) ([f67853f](https://github.com/e6qu/fun-refactor/commit/f67853f7270b5b64eb238a77177352ce0774c6e7))

## [0.126.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.126.0...fun-refactor-v0.126.1) (2027-01-01)


### Tests

* compare fr with what three pinned projects do under their own tests ([#727](https://github.com/e6qu/fun-refactor/issues/727)) ([c559807](https://github.com/e6qu/fun-refactor/commit/c559807a0a22438c2accc6ca1b85682f88554369))

## [0.126.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.125.0...fun-refactor-v0.126.0) (2026-12-31)


### Features

* check duplicates across files and name definitions the copies read apart ([#723](https://github.com/e6qu/fun-refactor/issues/723)) ([cddec0c](https://github.com/e6qu/fun-refactor/commit/cddec0cef13b25d7f6d264faae77f883db3a2a50))
* link variables a chart writes from a list, and answer dict for a Python dictionary ([#725](https://github.com/e6qu/fun-refactor/issues/725)) ([4b9f561](https://github.com/e6qu/fun-refactor/commit/4b9f5612b5e71f605c2a65a134e3cf028478a426))


### Documentation

* steer the plan by real tests and prepare the first real-repository round ([#726](https://github.com/e6qu/fun-refactor/issues/726)) ([c6ef82b](https://github.com/e6qu/fun-refactor/commit/c6ef82b502c8ce2f63e879e6098f9e6cf09b80f9))

## [0.125.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.124.0...fun-refactor-v0.125.0) (2026-12-30)


### Features

* find copied statement runs and say how duplicate copies relate ([#721](https://github.com/e6qu/fun-refactor/issues/721)) ([9a21ad8](https://github.com/e6qu/fun-refactor/commit/9a21ad833d6c4ba5d1d6364e21f0c398c4f70b8c))

## [0.124.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.123.0...fun-refactor-v0.124.0) (2026-12-29)


### Features

* trace values through Terraform module instances ([#719](https://github.com/e6qu/fun-refactor/issues/719)) ([f846e8b](https://github.com/e6qu/fun-refactor/commit/f846e8bb4a9610bec8d4b1e8444076d170279180))

## [0.123.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.122.0...fun-refactor-v0.123.0) (2026-12-29)


### Features

* follow imports, held objects and constants to environment reads ([#716](https://github.com/e6qu/fun-refactor/issues/716)) ([158e860](https://github.com/e6qu/fun-refactor/commit/158e8608707e4b76a9dc950134e7f097116cd868))
* trace tfvars files, object attributes, template variables, whole maps and conditions ([#718](https://github.com/e6qu/fun-refactor/issues/718)) ([932e2b8](https://github.com/e6qu/fun-refactor/commit/932e2b89025f873e66cb4b559c9887dcd6c96667))

## [0.122.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.121.0...fun-refactor-v0.122.0) (2026-12-28)


### Features

* infer types for built-in calls, operators, indexing and unpacked names ([#714](https://github.com/e6qu/fun-refactor/issues/714)) ([8b2fd6a](https://github.com/e6qu/fun-refactor/commit/8b2fd6abbdbd24c9a4feb482110af9ac5368090e))

## [0.121.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.120.0...fun-refactor-v0.121.0) (2026-12-28)


### Features

* read FastAPI forms, uploads and routes added in a loop ([#712](https://github.com/e6qu/fun-refactor/issues/712)) ([8d435ea](https://github.com/e6qu/fun-refactor/commit/8d435ea8764d756a40057b99e75abbc53504ba59))

## [0.120.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.119.0...fun-refactor-v0.120.0) (2026-12-27)


### Features

* translate most everyday Python forms exactly and close reported gaps ([#710](https://github.com/e6qu/fun-refactor/issues/710)) ([e6d0ab0](https://github.com/e6qu/fun-refactor/commit/e6d0ab07a3a2f5ebfa17f3e90a7627d4efad4119))

## [0.119.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.118.0...fun-refactor-v0.119.0) (2026-12-26)


### Features

* read FastAPI request bodies, dependencies and prefixes built from constants ([#707](https://github.com/e6qu/fun-refactor/issues/707)) ([72f510c](https://github.com/e6qu/fun-refactor/commit/72f510c61766e4bdc3417090343a272a2fc4495a))
* report translations that may behave differently and translate more forms exactly ([#709](https://github.com/e6qu/fun-refactor/issues/709)) ([2e40214](https://github.com/e6qu/fun-refactor/commit/2e40214a77d8ba170e63eae18947d86c6ef8772b))

## [0.118.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.117.0...fun-refactor-v0.118.0) (2026-12-24)


### Features

* follow calls through arguments, tables, decorators and operator methods ([#706](https://github.com/e6qu/fun-refactor/issues/706)) ([874d25c](https://github.com/e6qu/fun-refactor/commit/874d25c9a6c926e1145ff07bcc953508b6663db8))
* print lists in the source's form, translate more powers and change Go shared-type parameters ([#704](https://github.com/e6qu/fun-refactor/issues/704)) ([37b240a](https://github.com/e6qu/fun-refactor/commit/37b240a297c62e3fbd378899bc2b56669c032960))

## [0.117.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.116.0...fun-refactor-v0.117.0) (2026-12-22)


### Features

* close the forms the translation and flow checks left open ([#702](https://github.com/e6qu/fun-refactor/issues/702)) ([2aad6a9](https://github.com/e6qu/fun-refactor/commit/2aad6a928b9fd0791b9c44d8d3c23dd01bb45a8f))

## [0.116.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.115.0...fun-refactor-v0.116.0) (2026-12-21)


### Features

* check config origins, links and HTTP contracts against tools that evaluate ([#699](https://github.com/e6qu/fun-refactor/issues/699)) ([0b0c456](https://github.com/e6qu/fun-refactor/commit/0b0c456da11eb6d04ab4321a84e3ee59145a1ce0))
* check rename, signature changes, flow across functions and translation against running programs ([#701](https://github.com/e6qu/fun-refactor/issues/701)) ([c70f52e](https://github.com/e6qu/fun-refactor/commit/c70f52ec1ae7ca31ead58b64d667ca2562436c20))

## [0.115.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.114.2...fun-refactor-v0.115.0) (2026-12-20)


### Features

* check analysis answers against programs that run, and remove circular proofs ([#697](https://github.com/e6qu/fun-refactor/issues/697)) ([11781cf](https://github.com/e6qu/fun-refactor/commit/11781cf5947872fd9f694aa7d09085fa29804ae8))

## [0.114.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.114.1...fun-refactor-v0.114.2) (2026-12-19)


### Fixes

* count code that runs as reachable and mark calls the graph cannot see ([#695](https://github.com/e6qu/fun-refactor/issues/695)) ([cf34d3f](https://github.com/e6qu/fun-refactor/commit/cf34d3f469d8f5b3ca76b414fdbb837aeba4e70d))

## [0.114.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.114.0...fun-refactor-v0.114.1) (2026-12-18)


### Fixes

* keep behavior in rewrites, import changes and flag removal ([#693](https://github.com/e6qu/fun-refactor/issues/693)) ([d18af56](https://github.com/e6qu/fun-refactor/commit/d18af5618e1424ec5a4a61b27f4a3d48c964462f))
* keep behavior when moving code and restructuring ([#694](https://github.com/e6qu/fun-refactor/issues/694)) ([89d1762](https://github.com/e6qu/fun-refactor/commit/89d17624c78424578a3bbee27e1384f4c7191cd8))
* refuse refactorings that change when code runs ([#690](https://github.com/e6qu/fun-refactor/issues/690)) ([bfd2d4d](https://github.com/e6qu/fun-refactor/commit/bfd2d4d3fcb1e6df9e99d671fc262831e8e79702))

## [0.114.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.113.2...fun-refactor-v0.114.0) (2026-12-09)


### Features

* complete three bounded R4 follow-ups ([#685](https://github.com/e6qu/fun-refactor/issues/685)) ([08b1871](https://github.com/e6qu/fun-refactor/commit/08b1871b4205b7087a00cacb2dbb2f47bda6d177))

## [0.113.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.113.1...fun-refactor-v0.113.2) (2026-12-09)


### Fixes

* expand inline Python dictionary views in displays ([#683](https://github.com/e6qu/fun-refactor/issues/683)) ([4d42ae5](https://github.com/e6qu/fun-refactor/commit/4d42ae50653510113a86112d78a940ccd3c9c220))

## [0.113.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.113.0...fun-refactor-v0.113.1) (2026-12-08)


### Fixes

* verify installed workflows before uploading releases ([#679](https://github.com/e6qu/fun-refactor/issues/679)) ([0c7c21e](https://github.com/e6qu/fun-refactor/commit/0c7c21ee23c73190982aba2d95141480d4eb0b5a))

## [0.113.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.112.0...fun-refactor-v0.113.0) (2026-12-07)


### Features

* verify browser patch handoffs against native source ([#678](https://github.com/e6qu/fun-refactor/issues/678)) ([8993104](https://github.com/e6qu/fun-refactor/commit/8993104c26eaccb01a7503ce0b8dfe6ba397253f))

## [0.112.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.111.0...fun-refactor-v0.112.0) (2026-12-07)


### Features

* preserve TypeScript namespace exports when moving functions ([#675](https://github.com/e6qu/fun-refactor/issues/675)) ([a4cbb4b](https://github.com/e6qu/fun-refactor/commit/a4cbb4b5cbba49c1f48a9adb288e0db7b40f9b63))


### Fixes

* preserve exact Python integer floor division in Go ([#676](https://github.com/e6qu/fun-refactor/issues/676)) ([ac9f8dc](https://github.com/e6qu/fun-refactor/commit/ac9f8dce68b41f52f507819e9c3c976179314f4e))

## [0.111.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.110.2...fun-refactor-v0.111.0) (2026-12-06)


### Features

* trace Python dict popitem through shared helper calls ([#673](https://github.com/e6qu/fun-refactor/issues/673)) ([89838dd](https://github.com/e6qu/fun-refactor/commit/89838dd6cc2806dcc943cf829fdf9151997da12a))

## [0.110.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.110.1...fun-refactor-v0.110.2) (2026-12-06)


### Tests

* check Rust page-count source against its Lean model ([#670](https://github.com/e6qu/fun-refactor/issues/670)) ([06c5bef](https://github.com/e6qu/fun-refactor/commit/06c5befadd9385e78d75ff1006c43fbdef384b55))
* prove the new Rust last-page index against its spec ([#671](https://github.com/e6qu/fun-refactor/issues/671)) ([6765c73](https://github.com/e6qu/fun-refactor/commit/6765c734cff5c0380d2365ecf49366942172b42c))

## [0.110.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.110.0...fun-refactor-v0.110.1) (2026-12-01)


### Tests

* complete reserved validation and the R3 product decision ([#667](https://github.com/e6qu/fun-refactor/issues/667)) ([5b2e285](https://github.com/e6qu/fun-refactor/commit/5b2e285ec1c59bb56e199d4d22437f2950822e64))

## [0.110.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.109.0...fun-refactor-v0.110.0) (2026-12-01)


### Features

* complete checked proof workflows in existing Lean packages ([#665](https://github.com/e6qu/fun-refactor/issues/665)) ([1dbd60b](https://github.com/e6qu/fun-refactor/commit/1dbd60b46f3c8f3b3136d06419323baf6fb94dc4))

## [0.109.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.108.0...fun-refactor-v0.109.0) (2026-11-30)


### Features

* qualify support contracts and bounded native proof workflows ([#662](https://github.com/e6qu/fun-refactor/issues/662)) ([eff8f5c](https://github.com/e6qu/fun-refactor/commit/eff8f5c1ca342cbf5c386344402b5298f84c902d))


### Tests

* record initial product comparison and proof workflow decision ([#664](https://github.com/e6qu/fun-refactor/issues/664)) ([6c977a6](https://github.com/e6qu/fun-refactor/commit/6c977a6a09ecd663011c023f016c42e5a3ebca3b))

## [0.108.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.107.0...fun-refactor-v0.108.0) (2026-11-29)


### Features

* support Python dictionary iteration, tuple keys and indexed updates ([#659](https://github.com/e6qu/fun-refactor/issues/659)) ([f4d12b6](https://github.com/e6qu/fun-refactor/commit/f4d12b61ed140542c9f012dd97aebdcd92ef46fd))

## [0.107.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.106.1...fun-refactor-v0.107.0) (2026-11-28)


### Features

* require pinned Gruszka checks before proof delivery ([#657](https://github.com/e6qu/fun-refactor/issues/657)) ([0ec7414](https://github.com/e6qu/fun-refactor/commit/0ec74145394e59af7e7c4353b43462b63602a9d0))

## [0.106.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.106.0...fun-refactor-v0.106.1) (2026-11-28)


### Tests

* evaluate Gruszka across the complete proof workflow ([#654](https://github.com/e6qu/fun-refactor/issues/654)) ([4ace742](https://github.com/e6qu/fun-refactor/commit/4ace7422c84ed662af4c24ce9df8fcb52dfc68f8))
* retain completed Gruszka evidence and refresh SDK reports ([#656](https://github.com/e6qu/fun-refactor/issues/656)) ([b9ce2ad](https://github.com/e6qu/fun-refactor/commit/b9ce2ad524357d34d6e3074ae1dcfa29680986a9))

## [0.106.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.105.0...fun-refactor-v0.106.0) (2026-11-27)


### Features

* trace Python dictionary unions and pair updates ([#652](https://github.com/e6qu/fun-refactor/issues/652)) ([7716ef3](https://github.com/e6qu/fun-refactor/commit/7716ef366138d1b72c8ec2a465f9137cf775e299))


### Tests

* compare proof toolchain memory and retain admission limits ([#651](https://github.com/e6qu/fun-refactor/issues/651)) ([d8055e2](https://github.com/e6qu/fun-refactor/commit/d8055e29b898274058fb3079c46b8d861e1ff71a))

## [0.105.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.104.0...fun-refactor-v0.105.0) (2026-11-22)


### Features

* refactor Python signatures and trace dictionaries and variadic calls ([#649](https://github.com/e6qu/fun-refactor/issues/649)) ([cd1ff25](https://github.com/e6qu/fun-refactor/commit/cd1ff25b0c3fbd4a7f6926611883fa414615f990))

## [0.104.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.103.0...fun-refactor-v0.104.0) (2026-11-21)


### Features

* trace Python sequence unpacking and expanded calls ([#647](https://github.com/e6qu/fun-refactor/issues/647)) ([09ab8fa](https://github.com/e6qu/fun-refactor/commit/09ab8fafbac2d7829965e7b4aa47b15ffa7ce14a))

## [0.103.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.102.1...fun-refactor-v0.103.0) (2026-11-21)


### Features

* analyze Python list failures through handlers and cleanup ([#645](https://github.com/e6qu/fun-refactor/issues/645)) ([83c1578](https://github.com/e6qu/fun-refactor/commit/83c15781544222faabb4cf8597ccf6774bda95db))

## [0.102.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.102.0...fun-refactor-v0.102.1) (2026-11-21)


### Tests

* retain proof allocator comparison and admission limits ([#643](https://github.com/e6qu/fun-refactor/issues/643)) ([7bb6300](https://github.com/e6qu/fun-refactor/commit/7bb6300bd3fbe102d370798ae8e99fc328995542))

## [0.102.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.101.0...fun-refactor-v0.102.0) (2026-11-21)


### Features

* analyze Python list slices and shallow copies ([#641](https://github.com/e6qu/fun-refactor/issues/641)) ([da82fe0](https://github.com/e6qu/fun-refactor/commit/da82fe09123425b93f0ab2054a2d1d107621c307))

## [0.101.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.100.0...fun-refactor-v0.101.0) (2026-11-20)


### Features

* preserve returned and nested Python list identities ([#639](https://github.com/e6qu/fun-refactor/issues/639)) ([7877a6b](https://github.com/e6qu/fun-refactor/commit/7877a6b7c6cca468224cdb1747888e9ac5af0150))

## [0.100.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.99.2...fun-refactor-v0.100.0) (2026-11-20)


### Features

* extend shared-list analysis and checked helper calls ([#637](https://github.com/e6qu/fun-refactor/issues/637)) ([73dd85d](https://github.com/e6qu/fun-refactor/commit/73dd85d8975ad628c304f076e893ca9cdd79d265))

## [0.99.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.99.1...fun-refactor-v0.99.2) (2026-11-19)


### Tests

* retain proof memory findings and enforce diagnostic boundaries ([#634](https://github.com/e6qu/fun-refactor/issues/634)) ([92a3f5b](https://github.com/e6qu/fun-refactor/commit/92a3f5b45d8e5b4c4ca09265c33739875a02fca9))

## [0.99.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.99.0...fun-refactor-v0.99.1) (2026-11-19)


### Tests

* qualify Python coverage and repair native patch delivery ([#633](https://github.com/e6qu/fun-refactor/issues/633)) ([174080b](https://github.com/e6qu/fun-refactor/commit/174080b92fdc5439b8c3624e1b5e3cc306fcf4ae))

## [0.99.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.98.0...fun-refactor-v0.99.0) (2026-11-19)


### Features

* verify complete release bundles and qualification provenance ([#631](https://github.com/e6qu/fun-refactor/issues/631)) ([5fa3f7a](https://github.com/e6qu/fun-refactor/commit/5fa3f7a51fb81faffbdbcc9534f428657dd16bc9))


### Fixes

* qualify packaged products before publishing ([#629](https://github.com/e6qu/fun-refactor/issues/629)) ([a043991](https://github.com/e6qu/fun-refactor/commit/a043991a8bf493871f86197a59650f72a845ddda))

## [0.98.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.97.0...fun-refactor-v0.98.0) (2026-11-19)


### Features

* validate unfamiliar tasks and reduce complete workflow costs ([#628](https://github.com/e6qu/fun-refactor/issues/628)) ([2ada826](https://github.com/e6qu/fun-refactor/commit/2ada826c82a1010a5681f6256bc0da4d04e40f63))

## [0.97.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.96.0...fun-refactor-v0.97.0) (2026-11-18)


### Features

* complete browser review, recovery and interface handoffs ([#625](https://github.com/e6qu/fun-refactor/issues/625)) ([2068dc9](https://github.com/e6qu/fun-refactor/commit/2068dc9e55f77401f963575f0b5d9fb01153ade4))

## [0.96.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.95.0...fun-refactor-v0.96.0) (2026-11-18)


### Features

* check bounded Rust scalar connections to Lean models ([#624](https://github.com/e6qu/fun-refactor/issues/624)) ([fc72556](https://github.com/e6qu/fun-refactor/commit/fc725560cf4a302496eca3b7ae898c0451a8d41a))

## [0.95.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.94.0...fun-refactor-v0.95.0) (2026-11-18)


### Features

* expose graph evidence and track Python errors and shared lists ([#621](https://github.com/e6qu/fun-refactor/issues/621)) ([268c530](https://github.com/e6qu/fun-refactor/commit/268c530b874ef30969b99d01613ee549ac066b53))


### Fixes

* preserve evaluation and bindings across refactoring workflows ([#623](https://github.com/e6qu/fun-refactor/issues/623)) ([993a038](https://github.com/e6qu/fun-refactor/commit/993a038ac10b88841366bd2b2bfd5520f6ef9f43))

## [0.94.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.93.0...fun-refactor-v0.94.0) (2026-11-12)


### Features

* **proof:** list the product order facts first when division facts contain a product ([#619](https://github.com/e6qu/fun-refactor/issues/619)) ([7666442](https://github.com/e6qu/fun-refactor/commit/7666442e95f7ed62bd29e731d39998a92fcbdc39))

## [0.93.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.92.0...fun-refactor-v0.93.0) (2026-11-11)


### Features

* **proof:** point weak agents to proof start, division facts and three-part goals ([#616](https://github.com/e6qu/fun-refactor/issues/616)) ([ca615f6](https://github.com/e6qu/fun-refactor/commit/ca615f6a27bcea82b004dd7670eb00cde762705d))

## [0.92.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.91.1...fun-refactor-v0.92.0) (2026-11-11)


### Features

* **proof:** report the full proof check when proof save is rejected ([24a8306](https://github.com/e6qu/fun-refactor/commit/24a8306e2f1f613c8a1f846f05e494d67fbf4349))

## [0.91.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.91.0...fun-refactor-v0.91.1) (2026-11-10)


### Documentation

* publish saved answer costs and reconcile current evidence ([5e46256](https://github.com/e6qu/fun-refactor/commit/5e46256dd9ec7f45c615c372b4119b1dc7a7dd5b))
* publish saved answer costs and reconcile current evidence ([878526b](https://github.com/e6qu/fun-refactor/commit/878526b6a6f0ba995f690f42f0846b0d25d35e21))
* publish saved answer costs and reconcile current evidence ([9616ed6](https://github.com/e6qu/fun-refactor/commit/9616ed67cf649aee66c92860b6f0563f38a92192))
* publish saved answer costs and reconcile current evidence ([3fca6a0](https://github.com/e6qu/fun-refactor/commit/3fca6a0f2dc8f847ad6ec78e1cd059dc67860761))


### Tests

* recheck familiar project changes after release integration ([4c479db](https://github.com/e6qu/fun-refactor/commit/4c479db99ff5961da1f73fe72b7ba4a0577155cd))
* recheck familiar project changes after release integration ([e852962](https://github.com/e6qu/fun-refactor/commit/e852962b854f0316b609eac71ba89d570ee3c2fe))
* recheck familiar project changes after release integration ([08c46f3](https://github.com/e6qu/fun-refactor/commit/08c46f3ef6abaa96218be44ebf912436894fae47))
* recheck familiar project changes after release integration ([d52b809](https://github.com/e6qu/fun-refactor/commit/d52b809966f653c35535a22a3908948859e929f3))
* retain checked translations and Python effect explanations ([2e749a6](https://github.com/e6qu/fun-refactor/commit/2e749a6fce3b32e88dc254dc69e8887ba4aef63d))
* retain checked translations and Python effect explanations ([5e8bd93](https://github.com/e6qu/fun-refactor/commit/5e8bd93d2053a4a1bf52a650798cebd88156fb0c))
* retain checked translations and Python effect explanations ([e0d1ebc](https://github.com/e6qu/fun-refactor/commit/e0d1ebce21a7360ad6d2f1b7f64c75e68cd347af))
* retain checked translations and Python effect explanations ([8a3e8bc](https://github.com/e6qu/fun-refactor/commit/8a3e8bcd1bc976b63c923f98f356678dac812b72))
* retain complete CLI and Python project session costs ([6933ef2](https://github.com/e6qu/fun-refactor/commit/6933ef24b09bd5b8824a721b5a0af677d590f0bb))
* retain complete CLI and Python project session costs ([b73abaf](https://github.com/e6qu/fun-refactor/commit/b73abaf000e118829d1e989012adff91afa6775c))
* retain complete CLI and Python project session costs ([86b5650](https://github.com/e6qu/fun-refactor/commit/86b5650173a9d1ebb8a55d98e66362537bc08532))
* retain complete CLI and Python project session costs ([d833a12](https://github.com/e6qu/fun-refactor/commit/d833a12268f17a73faba7d57f4344cbbf37c5b06))
* retain current consumer discovery and checked delivery ([5e3db59](https://github.com/e6qu/fun-refactor/commit/5e3db591bc72320bca63bf3217be9f363ad88b06))
* retain current consumer discovery and checked delivery ([3d57a37](https://github.com/e6qu/fun-refactor/commit/3d57a37d8c5457e0354bc11efa37ab100f93c9f4))
* retain current consumer discovery and checked delivery ([d8d36a0](https://github.com/e6qu/fun-refactor/commit/d8d36a040ba324bac9b8499c6b9f34b50773595f))
* retain current consumer discovery and checked delivery ([133fcd2](https://github.com/e6qu/fun-refactor/commit/133fcd206052b0f08c092f0519be54fd0995c16a))
* retain current package answers beside original unread provenance ([6f77d4a](https://github.com/e6qu/fun-refactor/commit/6f77d4a7951e4644cfbec7378fd7b6107342b660))
* retain current package answers beside original unread provenance ([2e5550b](https://github.com/e6qu/fun-refactor/commit/2e5550be9b024b4c891186708409b4297c1a5159))
* retain current package answers beside original unread provenance ([5124c1f](https://github.com/e6qu/fun-refactor/commit/5124c1fa6074e1080ff0756fe0029ef6bbc4d0fc))
* retain current package answers beside original unread provenance ([c77398f](https://github.com/e6qu/fun-refactor/commit/c77398fe06ecbac770ebf6e4bf19743ba63b028b))
* retain current scalar summary evidence and delivery gates ([ef661b6](https://github.com/e6qu/fun-refactor/commit/ef661b6613c2147089440e7c93cc729d77cce206))
* retain current scalar summary evidence and delivery gates ([f0074ce](https://github.com/e6qu/fun-refactor/commit/f0074ce6d33574098aebd0148a11863e21e35f8d))
* retain current scalar summary evidence and delivery gates ([5450530](https://github.com/e6qu/fun-refactor/commit/545053015320413b54b6cd8c360f4d463969e130))
* retain current scalar summary evidence and delivery gates ([f4c13d1](https://github.com/e6qu/fun-refactor/commit/f4c13d179e7a4169d56637c6339488cb8a70a23a))
* retain fresh workflow and recovery reports ([0642045](https://github.com/e6qu/fun-refactor/commit/0642045fb057e39765aa752163d7ca2d5c2e2118))
* retain fresh workflow and recovery reports ([26ae1af](https://github.com/e6qu/fun-refactor/commit/26ae1af6ebe51fb7550356bebfd15dbd029c1c41))
* retain fresh workflow and recovery reports ([ae7ebc8](https://github.com/e6qu/fun-refactor/commit/ae7ebc8a2affb39762448e75825984a447405867))
* retain fresh workflow and recovery reports ([a13a29b](https://github.com/e6qu/fun-refactor/commit/a13a29bbaeb8a415fae1fc3f098a2566526daa09))

## [0.91.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.90.0...fun-refactor-v0.91.0) (2026-11-09)


### Features

* list library facts in proof start and rerun page count ([#607](https://github.com/e6qu/fun-refactor/issues/607)) ([b0933ca](https://github.com/e6qu/fun-refactor/commit/b0933ca12c936f82f74e2776f4d142e357af1241))

## [0.90.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.89.3...fun-refactor-v0.90.0) (2026-11-08)


### Features

* deliver proofs in one call and give proof studies 300 seconds ([#606](https://github.com/e6qu/fun-refactor/issues/606)) ([bae6218](https://github.com/e6qu/fun-refactor/commit/bae621829e0948cc54ce174600e36699a188b47b))

## [0.89.3](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.89.2...fun-refactor-v0.89.3) (2026-11-06)


### Tests

* check whether division facts help agents finish proofs ([#604](https://github.com/e6qu/fun-refactor/issues/604)) ([bff33bf](https://github.com/e6qu/fun-refactor/commit/bff33bf4f0f5f743df0efa11c2dc6b8ed72717e6))

## [0.89.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.89.1...fun-refactor-v0.89.2) (2026-11-05)


### Fixes

* reduce Lean proof memory and preserve timed-out attempts ([#601](https://github.com/e6qu/fun-refactor/issues/601)) ([3637687](https://github.com/e6qu/fun-refactor/commit/36376876f2d7fe8479049765aec307582f3b9086))

## [0.89.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.89.0...fun-refactor-v0.89.1) (2026-11-04)


### Tests

* distinguish division mistakes in the full page-count proof ([#599](https://github.com/e6qu/fun-refactor/issues/599)) ([5ceb2c6](https://github.com/e6qu/fun-refactor/commit/5ceb2c67723786d2699271ac3aac6f9de289e5d4))

## [0.89.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.88.0...fun-refactor-v0.89.0) (2026-11-04)


### Features

* check native proof delivery and retain all twelve outcomes ([#597](https://github.com/e6qu/fun-refactor/issues/597)) ([075afa7](https://github.com/e6qu/fun-refactor/commit/075afa71768ccb993aad1e197965b2f4a04d268c))

## [0.88.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.87.0...fun-refactor-v0.88.0) (2026-11-03)


### Features

* save checked proofs clearly and deliver their edits together ([#593](https://github.com/e6qu/fun-refactor/issues/593)) ([0a275ca](https://github.com/e6qu/fun-refactor/commit/0a275ca4984cc89515e6c1b4cb2b075d9af094e7))

## [0.87.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.86.1...fun-refactor-v0.87.0) (2026-11-02)


### Features

* show agents their current Lean proof goals ([#591](https://github.com/e6qu/fun-refactor/issues/591)) ([7a98fad](https://github.com/e6qu/fun-refactor/commit/7a98faddb716528b2cd88c3b187a4229ee1722dd))


### Tests

* measure proof guidance on executable algorithms ([#592](https://github.com/e6qu/fun-refactor/issues/592)) ([c8c7d24](https://github.com/e6qu/fun-refactor/commit/c8c7d24177a2961594b2d6ef97df0909be1aba90))

## [0.86.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.86.0...fun-refactor-v0.86.1) (2026-10-29)


### Fixes

* repair rejected Lean proofs and finish the agent comparison ([#588](https://github.com/e6qu/fun-refactor/issues/588)) ([9892204](https://github.com/e6qu/fun-refactor/commit/98922044bd34ce29c967e93d0ee911a5bc3ac71d))

## [0.86.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.85.0...fun-refactor-v0.86.0) (2026-10-27)


### Features

* write and check access, page-count and range proofs ([#587](https://github.com/e6qu/fun-refactor/issues/587)) ([0743602](https://github.com/e6qu/fun-refactor/commit/0743602d44210567473ce1111b6d9255be3e219c))

## [0.85.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.84.3...fun-refactor-v0.85.0) (2026-10-26)


### Features

* help smaller agents deliver checked multi-file code changes ([#585](https://github.com/e6qu/fun-refactor/issues/585)) ([fb246b6](https://github.com/e6qu/fun-refactor/commit/fb246b607598cfb300b4c97544592a27ab612399))

## [0.84.3](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.84.2...fun-refactor-v0.84.3) (2026-10-25)


### Tests

* complete M1 with checked rename, repair and proof attempts ([#583](https://github.com/e6qu/fun-refactor/issues/583)) ([41dedee](https://github.com/e6qu/fun-refactor/commit/41dedeeac8261a2c09b0eec0aa38e436e3488768))

## [0.84.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.84.1...fun-refactor-v0.84.2) (2026-10-25)


### Documentation

* focus fr on refactoring, code changes and Lean proofs ([#581](https://github.com/e6qu/fun-refactor/issues/581)) ([df68127](https://github.com/e6qu/fun-refactor/commit/df681279912fe8dcc30fa7937d13eeacca8ac958))

## [0.84.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.84.0...fun-refactor-v0.84.1) (2026-10-24)


### Documentation

* make the roadmap and guides concrete ([#579](https://github.com/e6qu/fun-refactor/issues/579)) ([c923d3c](https://github.com/e6qu/fun-refactor/commit/c923d3cde752ab7c09b8f922ef43d7dc75349212))

## [0.84.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.83.0...fun-refactor-v0.84.0) (2026-10-24)


### Features

* follow explicit Python errors into matching handlers ([#577](https://github.com/e6qu/fun-refactor/issues/577)) ([752af56](https://github.com/e6qu/fun-refactor/commit/752af561fbd698f598f2786d3957c3d7e68a3180))

## [0.83.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.82.0...fun-refactor-v0.83.0) (2026-10-24)


### Features

* follow Python values through finally cleanup ([#575](https://github.com/e6qu/fun-refactor/issues/575)) ([c8eb963](https://github.com/e6qu/fun-refactor/commit/c8eb9635112568f0a6af9a251c15d9821ce57c32))

## [0.82.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.81.2...fun-refactor-v0.82.0) (2026-10-24)


### Features

* follow customer text through Python string operations ([#573](https://github.com/e6qu/fun-refactor/issues/573)) ([b83a995](https://github.com/e6qu/fun-refactor/commit/b83a9950f4917497e06b0d75fb61c222e8d88cc0))

## [0.81.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.81.1...fun-refactor-v0.81.2) (2026-10-23)


### Fixes

* keep translated integer division exact and explain Python limits ([#571](https://github.com/e6qu/fun-refactor/issues/571)) ([7c7db95](https://github.com/e6qu/fun-refactor/commit/7c7db95e843dae996bd31052b4645c7c7e683778))

## [0.81.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.81.0...fun-refactor-v0.81.1) (2026-10-23)


### Tests

* resume paused repairs and preserve other changes ([#569](https://github.com/e6qu/fun-refactor/issues/569)) ([03fbb71](https://github.com/e6qu/fun-refactor/commit/03fbb71e219a2b756ab0ce2daa7bb1e35b1c3eae))

## [0.81.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.80.1...fun-refactor-v0.81.0) (2026-10-23)


### Features

* check agent tool setups and reject incomplete task repairs ([#568](https://github.com/e6qu/fun-refactor/issues/568)) ([a65100e](https://github.com/e6qu/fun-refactor/commit/a65100e87253f836d1a3dc235b5d5180c9921e1b))


### Fixes

* prepare fair agent comparisons and finish release downloads ([#565](https://github.com/e6qu/fun-refactor/issues/565)) ([412f3a2](https://github.com/e6qu/fun-refactor/commit/412f3a276e04e96bfd350805d7f3321ea7854771))

## [0.80.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.80.0...fun-refactor-v0.80.1) (2026-10-22)


### Fixes

* refresh merged measurements and check them in CI ([#564](https://github.com/e6qu/fun-refactor/issues/564)) ([303c577](https://github.com/e6qu/fun-refactor/commit/303c577e34da1a7edf4dec26ff89e8d340dd4182))

## [0.80.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.79.3...fun-refactor-v0.80.0) (2026-10-22)


### Features

* make fr usable by agents and measure complete task costs ([#562](https://github.com/e6qu/fun-refactor/issues/562)) ([139a122](https://github.com/e6qu/fun-refactor/commit/139a1221d0526f450852962322d533fb3d852661))

## [0.79.3](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.79.2...fun-refactor-v0.79.3) (2026-10-22)


### Documentation

* focus the roadmap on the next three PRs ([#560](https://github.com/e6qu/fun-refactor/issues/560)) ([fbbc0c0](https://github.com/e6qu/fun-refactor/commit/fbbc0c08b97a0f15625a02a19ce33a3bb83b128f))

## [0.79.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.79.1...fun-refactor-v0.79.2) (2026-10-22)


### Performance

* avoid repeated hashing and release temporary answer data ([#557](https://github.com/e6qu/fun-refactor/issues/557)) ([b4c639c](https://github.com/e6qu/fun-refactor/commit/b4c639c34f1362b9d8e63d063e3c071eb4dd04a2))


### Documentation

* explain agent setup and remaining project goals ([#559](https://github.com/e6qu/fun-refactor/issues/559)) ([d0207c8](https://github.com/e6qu/fun-refactor/commit/d0207c8705a7b677c3e6bd17f3696fdeb5f7cbbc))

## [0.79.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.79.0...fun-refactor-v0.79.1) (2026-10-21)


### Performance

* save answers in one database transaction ([#555](https://github.com/e6qu/fun-refactor/issues/555)) ([b5d6821](https://github.com/e6qu/fun-refactor/commit/b5d68215c9c428a00d03ca8f96bd8b3cfdd89b79))

## [0.79.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.78.1...fun-refactor-v0.79.0) (2026-10-21)


### Features

* deliver real project changes and keep saved findings current ([dc8836a](https://github.com/e6qu/fun-refactor/commit/dc8836a957c9c021fdd8fc2f7907df76760f0fd0))


### Performance

* avoid repeatedly hashing saved answers ([cc5e278](https://github.com/e6qu/fun-refactor/commit/cc5e27808744516504c349c1bb7351800a0a271b))


### Tests

* measure the cost of resuming work on real projects ([c431636](https://github.com/e6qu/fun-refactor/commit/c431636b9b9203f5a08aa682e0a1530b22850ad9))

## [0.78.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.78.0...fun-refactor-v0.78.1) (2026-10-20)


### Documentation

* make real project changes the next milestone ([#549](https://github.com/e6qu/fun-refactor/issues/549)) ([06294a6](https://github.com/e6qu/fun-refactor/commit/06294a686ef7ebe29987787bd2ef29b441ac0147))

## [0.78.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.77.0...fun-refactor-v0.78.0) (2026-10-20)


### Features

* finish package questions across three independent projects ([#547](https://github.com/e6qu/fun-refactor/issues/547)) ([a55bb79](https://github.com/e6qu/fun-refactor/commit/a55bb79e4596b228c9ec3e80c41473e422692eb7))

## [0.77.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.76.0...fun-refactor-v0.77.0) (2026-10-20)


### Features

* answer original package questions across independent projects ([#545](https://github.com/e6qu/fun-refactor/issues/545)) ([62eb040](https://github.com/e6qu/fun-refactor/commit/62eb040fc56dce18600dd328a01722b6be03e0c7))

## [0.76.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.75.0...fun-refactor-v0.76.0) (2026-10-19)


### Features

* check dictionary arguments in Python startup functions ([#543](https://github.com/e6qu/fun-refactor/issues/543)) ([7ce2e0a](https://github.com/e6qu/fun-refactor/commit/7ce2e0a2e582cc827188795458bb0d164ba03314))

## [0.75.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.74.3...fun-refactor-v0.75.0) (2026-10-19)


### Features

* check startup loops that copy known dictionary entries ([#541](https://github.com/e6qu/fun-refactor/issues/541)) ([c71b722](https://github.com/e6qu/fun-refactor/commit/c71b7224139f772066b359296fe6b8112ea92c4c))

## [0.74.3](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.74.2...fun-refactor-v0.74.3) (2026-10-19)


### Tests

* compare two helper questions together and separately ([#538](https://github.com/e6qu/fun-refactor/issues/538)) ([8ca25c2](https://github.com/e6qu/fun-refactor/commit/8ca25c2d72484b7e66f49b279f8b5009c68f3d6e))

## [0.74.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.74.1...fun-refactor-v0.74.2) (2026-10-19)


### Tests

* measure repeated Python questions and fix CI package downloads ([#537](https://github.com/e6qu/fun-refactor/issues/537)) ([c2478e2](https://github.com/e6qu/fun-refactor/commit/c2478e2c9c6e86414d5c2bf5d69e6bcf97da97f3))

## [0.74.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.74.0...fun-refactor-v0.74.1) (2026-10-19)


### Tests

* measure Python setup costs and fix the audit timeout ([#535](https://github.com/e6qu/fun-refactor/issues/535)) ([a94ad92](https://github.com/e6qu/fun-refactor/commit/a94ad9226c4417cfa80fc89a47fc395a2cee66e7))

## [0.74.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.73.0...fun-refactor-v0.74.0) (2026-10-18)


### Features

* reuse checked Python setup for later questions ([#532](https://github.com/e6qu/fun-refactor/issues/532)) ([030a4a6](https://github.com/e6qu/fun-refactor/commit/030a4a62d8fe69f7c091272df069a7878457df73))


### Tests

* measure the full cost of reusing Python setup ([#533](https://github.com/e6qu/fun-refactor/issues/533)) ([957d8f9](https://github.com/e6qu/fun-refactor/commit/957d8f9510f3b085a494561604608be7fe82f205))

## [0.73.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.72.0...fun-refactor-v0.73.0) (2026-10-18)


### Features

* check imports once when checking several Python functions ([#530](https://github.com/e6qu/fun-refactor/issues/530)) ([b0ada29](https://github.com/e6qu/fun-refactor/commit/b0ada2922fc0b332990871f9bbc57a6d8663c4b6))

## [0.72.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.71.1...fun-refactor-v0.72.0) (2026-10-18)


### Features

* check small Python startup functions before tracing helpers ([#528](https://github.com/e6qu/fun-refactor/issues/528)) ([9307b8e](https://github.com/e6qu/fun-refactor/commit/9307b8e3cdce964a27bd134e2c6f5d5ff4bcf01f))

## [0.71.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.71.0...fun-refactor-v0.71.1) (2026-10-17)


### Tests

* explain why Python library checks remain unfinished ([#526](https://github.com/e6qu/fun-refactor/issues/526)) ([a6f87f7](https://github.com/e6qu/fun-refactor/commit/a6f87f7d22af0c20a723d67a43c21c2274db617b))

## [0.71.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.70.0...fun-refactor-v0.71.0) (2026-10-17)


### Features

* trace Python calls that replace stored defaults ([#524](https://github.com/e6qu/fun-refactor/issues/524)) ([54e8546](https://github.com/e6qu/fun-refactor/commit/54e8546e9ae1ebddf4294241571ca9f75449a8a9))

## [0.70.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.69.0...fun-refactor-v0.70.0) (2026-10-17)


### Features

* explain why Python import traces cannot finish ([#522](https://github.com/e6qu/fun-refactor/issues/522)) ([b86c6ac](https://github.com/e6qu/fun-refactor/commit/b86c6accb7c209bbbcf9e1e12b6b6fd35057517b))

## [0.69.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.68.0...fun-refactor-v0.69.0) (2026-10-17)


### Features

* trace Python defaults when settings have another name ([#519](https://github.com/e6qu/fun-refactor/issues/519)) ([758974a](https://github.com/e6qu/fun-refactor/commit/758974a6af1b0ed560eb3a183c9f13eaeac198d7))


### Tests

* compare ways to check Python quantity limits ([#521](https://github.com/e6qu/fun-refactor/issues/521)) ([7c99d07](https://github.com/e6qu/fun-refactor/commit/7c99d078a1856403e668c2c241f27d2e1380a65e))

## [0.68.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.67.1...fun-refactor-v0.68.0) (2026-10-17)


### Features

* trace Python calls that use defaults from another file ([#517](https://github.com/e6qu/fun-refactor/issues/517)) ([6c6f693](https://github.com/e6qu/fun-refactor/commit/6c6f6938bf497ef88552d6fd2429fcef279ca26f))

## [0.67.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.67.0...fun-refactor-v0.67.1) (2026-10-16)


### Performance

* save Python test results without rewriting earlier cases ([#514](https://github.com/e6qu/fun-refactor/issues/514)) ([c1af023](https://github.com/e6qu/fun-refactor/commit/c1af023f853e9c575f5fd06ab25c46d77a44a9fc))

## [0.67.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.66.0...fun-refactor-v0.67.0) (2026-10-16)


### Features

* trace Python helpers beside stored function defaults ([#512](https://github.com/e6qu/fun-refactor/issues/512)) ([1cbeaa9](https://github.com/e6qu/fun-refactor/commit/1cbeaa9c893ecd757e39274b60daa563f9ab7447))

## [0.66.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.65.0...fun-refactor-v0.66.0) (2026-10-16)


### Features

* explain what blocks Python tracing during imports ([#509](https://github.com/e6qu/fun-refactor/issues/509)) ([bb44696](https://github.com/e6qu/fun-refactor/commit/bb446966f8dd028af23c5edfc4836de1de48cce1))

## [0.65.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.64.0...fun-refactor-v0.65.0) (2026-10-16)


### Features

* trace Python helpers when files import each other ([#508](https://github.com/e6qu/fun-refactor/issues/508)) ([44ac351](https://github.com/e6qu/fun-refactor/commit/44ac351e3e0175466221f4373a950ed6827add40))

## [0.64.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.63.2...fun-refactor-v0.64.0) (2026-10-15)


### Features

* trace Python helpers beside callback table setup ([#506](https://github.com/e6qu/fun-refactor/issues/506)) ([31d9a90](https://github.com/e6qu/fun-refactor/commit/31d9a903dd00f028015b708b5d0decc8f63ee21b))

## [0.63.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.63.1...fun-refactor-v0.63.2) (2026-10-15)


### Fixes

* share named import searches and stop stale Pages deploys ([#503](https://github.com/e6qu/fun-refactor/issues/503)) ([0cf0e4b](https://github.com/e6qu/fun-refactor/commit/0cf0e4b4fdec114d32a453a6cd86cb5bf505d14c))


### Documentation

* explain concepts, tutorials and benchmark costs ([#505](https://github.com/e6qu/fun-refactor/issues/505)) ([278e8cb](https://github.com/e6qu/fun-refactor/commit/278e8cbaa84c5e1f70920c2f2aab405f4281dbd3))

## [0.63.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.63.0...fun-refactor-v0.63.1) (2026-10-15)


### Fixes

* allow unused imports of known Python values ([#496](https://github.com/e6qu/fun-refactor/issues/496)) ([1b99753](https://github.com/e6qu/fun-refactor/commit/1b99753c841b64c6d2cbe020510c5f6070a57618))
* bind scalar defaults and balance SDK checks ([#499](https://github.com/e6qu/fun-refactor/issues/499)) ([ac3b9a8](https://github.com/e6qu/fun-refactor/commit/ac3b9a838e7cf009d7c9abf875c159791ffce42d))
* defer unused Python functions with known named defaults ([#498](https://github.com/e6qu/fun-refactor/issues/498)) ([f077b9d](https://github.com/e6qu/fun-refactor/commit/f077b9d61e321eef15a228165e7de2d5fad76c9d))
* keep builtin type maps from blocking Python helper traces ([#500](https://github.com/e6qu/fun-refactor/issues/500)) ([b4d832f](https://github.com/e6qu/fun-refactor/commit/b4d832fe165578deb509d888268c64574b402f57))
* keep unused builtin subclasses from blocking Python traces ([#501](https://github.com/e6qu/fun-refactor/issues/501)) ([057e8fe](https://github.com/e6qu/fun-refactor/commit/057e8fee41eaf36736970c129b29e8ca9d85df37))

## [0.63.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.62.0...fun-refactor-v0.63.0) (2026-10-14)


### Features

* follow Python helpers through plain function aliases ([#491](https://github.com/e6qu/fun-refactor/issues/491)) ([b8ca2d8](https://github.com/e6qu/fun-refactor/commit/b8ca2d863eb74c7789d8760c3630aa9aad98143c))
* trace Python helpers beside unused built-in references ([#492](https://github.com/e6qu/fun-refactor/issues/492)) ([31ffe3f](https://github.com/e6qu/fun-refactor/commit/31ffe3f46f8c69d660e24cc585c9cf53c2e0d4e8))
* trace Python helpers with literal module collections ([#490](https://github.com/e6qu/fun-refactor/issues/490)) ([18dd6c6](https://github.com/e6qu/fun-refactor/commit/18dd6c6d7d9e723a8cc913a99ddf27ab0d6655c4))
* trace Python helpers with literal package metadata ([#488](https://github.com/e6qu/fun-refactor/issues/488)) ([8484174](https://github.com/e6qu/fun-refactor/commit/848417495aa2527518e1df564e606f0affc5663b))


### Fixes

* preserve Python traces across literal function documentation ([#495](https://github.com/e6qu/fun-refactor/issues/495)) ([e0b9978](https://github.com/e6qu/fun-refactor/commit/e0b9978bbad827a94025fb2111fff6fcc4f42332))


### Documentation

* explain project goals and tasks through user examples ([#493](https://github.com/e6qu/fun-refactor/issues/493)) ([166808f](https://github.com/e6qu/fun-refactor/commit/166808fac5bc94a708daf1b20490033b2425f934))
* explain remaining guides and separate current work from history ([#494](https://github.com/e6qu/fun-refactor/issues/494)) ([a67319c](https://github.com/e6qu/fun-refactor/commit/a67319cf4ab52064b60ca56da167053606a01d12))

## [0.62.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.61.0...fun-refactor-v0.62.0) (2026-10-13)


### Features

* trace Python helpers with postponed annotations ([#486](https://github.com/e6qu/fun-refactor/issues/486)) ([dd5ab96](https://github.com/e6qu/fun-refactor/commit/dd5ab96a942ba68a3a30a375259fe99cb7f32e8c))

## [0.61.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.60.0...fun-refactor-v0.61.0) (2026-10-13)


### Features

* explain unchecked Python module initialization ([#484](https://github.com/e6qu/fun-refactor/issues/484)) ([aa3d306](https://github.com/e6qu/fun-refactor/commit/aa3d306af39e8208890302f6a11a9c10b88bcef1))

## [0.60.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.59.1...fun-refactor-v0.60.0) (2026-10-13)


### Features

* trace helpers through plain class initialization ([#482](https://github.com/e6qu/fun-refactor/issues/482)) ([8526349](https://github.com/e6qu/fun-refactor/commit/8526349449c618fd9c6d5ef3145db9ab38a3a8a5))

## [0.59.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.59.0...fun-refactor-v0.59.1) (2026-10-12)


### Fixes

* preserve Python package members when resolving imports ([#479](https://github.com/e6qu/fun-refactor/issues/479)) ([8032afd](https://github.com/e6qu/fun-refactor/commit/8032afd6f6bcf6299834c4e4cd701080792a3618))

## [0.59.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.58.2...fun-refactor-v0.59.0) (2026-10-12)


### Features

* support fixed-slot helpers with strict current flow contracts ([#474](https://github.com/e6qu/fun-refactor/issues/474)) ([144c515](https://github.com/e6qu/fun-refactor/commit/144c515fbcda488bade709d400bc3bceadb41e9e))


### Fixes

* admit inert scalar module bindings without hiding name conflicts ([#477](https://github.com/e6qu/fun-refactor/issues/477)) ([e9593e1](https://github.com/e6qu/fun-refactor/commit/e9593e13590dc550c7d4d33cc68e2991807efbd1))
* separate inert declarations from deferred function execution ([#476](https://github.com/e6qu/fun-refactor/issues/476)) ([601959c](https://github.com/e6qu/fun-refactor/commit/601959c3713099841c67f1c4d70a13d6965b58d6))

## [0.58.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.58.1...fun-refactor-v0.58.2) (2026-10-12)


### Fixes

* stabilize workflow evidence and accept the Python contract ([#472](https://github.com/e6qu/fun-refactor/issues/472)) ([aad6dc3](https://github.com/e6qu/fun-refactor/commit/aad6dc34cb48ff27c01ad964a425c94167053347))


### Tests

* retain a frozen Python repository flow baseline ([#473](https://github.com/e6qu/fun-refactor/issues/473)) ([1a940c5](https://github.com/e6qu/fun-refactor/commit/1a940c5f3df0f71bc43f5e879d48946d3b5d14dc))
* specify Python refusals and analysis boundaries ([#469](https://github.com/e6qu/fun-refactor/issues/469)) ([5e53a07](https://github.com/e6qu/fun-refactor/commit/5e53a07cb22eeef3085c154a431960cc26db0c08))

## [0.58.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.58.0...fun-refactor-v0.58.1) (2026-10-11)


### Fixes

* define Python behavior contracts and ignore expression comments ([bd755f1](https://github.com/e6qu/fun-refactor/commit/bd755f188c328ae18bc32a631471fa659c11cb4e))
* reject ambiguous semantic bodies and verify language profiles ([aa6a2fa](https://github.com/e6qu/fun-refactor/commit/aa6a2fa6035c6d56cc5d846889a8dc88d68b5c45))

## [0.58.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.57.0...fun-refactor-v0.58.0) (2026-10-10)


### Features

* resume checked delivery after applied-state failures ([11dd352](https://github.com/e6qu/fun-refactor/commit/11dd352881f2c64ddf72b6cc86a9bc7782708fa8))
* simplify guided body edits and verify failure recovery ([13b2cf9](https://github.com/e6qu/fun-refactor/commit/13b2cf905154ad05427d1882df55cdcef70e82e8))


### Refactoring

* remove redundant guide refresh from checked writes ([5712f37](https://github.com/e6qu/fun-refactor/commit/5712f376586c47b02e53c6e7ca69c7a30c6d42d0))


### Tests

* separate streaming fragmentation from delivery duration ([cbc7ad3](https://github.com/e6qu/fun-refactor/commit/cbc7ad31ba878c58963b84da41d518178bd50abd))
* verify source repair and ordered patch delivery ([b16e3d0](https://github.com/e6qu/fun-refactor/commit/b16e3d0880959ec1eb17f0e3587f09ae2ac0eeee))

## [0.57.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.56.0...fun-refactor-v0.57.0) (2026-10-09)


### Features

* grade configured changes and retain the CPU-limited pilot ([#456](https://github.com/e6qu/fun-refactor/issues/456)) ([aa6d7df](https://github.com/e6qu/fun-refactor/commit/aa6d7df5b6c2524ac77579f6ee36aeb53d00069e))

## [0.56.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.55.0...fun-refactor-v0.56.0) (2026-10-08)


### Features

* add configured code-change trials with bounded client resources ([3b633a9](https://github.com/e6qu/fun-refactor/commit/3b633a9c00e505d0578faf35f95168cf1abfabac))
* track scoped review coverage and verify packaging policies ([#453](https://github.com/e6qu/fun-refactor/issues/453)) ([410482c](https://github.com/e6qu/fun-refactor/commit/410482ce4702093061968f8578af81b6ff83210f))

## [0.55.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.54.3...fun-refactor-v0.55.0) (2026-10-07)


### Features

* freeze reasoning effort and verify bounded OpenCode reviews ([#451](https://github.com/e6qu/fun-refactor/issues/451)) ([f14f8e6](https://github.com/e6qu/fun-refactor/commit/f14f8e6f0e0ce4f01ba10a4af6f0a9aa7d608b06))

## [0.54.3](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.54.2...fun-refactor-v0.54.3) (2026-10-07)


### Fixes

* preserve provider metadata in bounded OpenCode reviews ([#449](https://github.com/e6qu/fun-refactor/issues/449)) ([23631d4](https://github.com/e6qu/fun-refactor/commit/23631d4698f1d96ff328019dcc525385e4ed8732))

## [0.54.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.54.1...fun-refactor-v0.54.2) (2026-10-07)


### Tests

* diagnose client memory peaks and isolate catalog loading ([#447](https://github.com/e6qu/fun-refactor/issues/447)) ([f3dac2c](https://github.com/e6qu/fun-refactor/commit/f3dac2c4502faf941760582223e2a6cde9188fcc))

## [0.54.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.54.0...fun-refactor-v0.54.1) (2026-10-07)


### Tests

* prepare packaging changes within client resource limits ([#445](https://github.com/e6qu/fun-refactor/issues/445)) ([948e11c](https://github.com/e6qu/fun-refactor/commit/948e11ca36c51ccb3e41dc39b2aac01a0d99be87))

## [0.54.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.53.0...fun-refactor-v0.54.0) (2026-10-06)


### Features

* collect bounded source reviews with provider-specific credentials ([#442](https://github.com/e6qu/fun-refactor/issues/442)) ([6975d8e](https://github.com/e6qu/fun-refactor/commit/6975d8e23c792c49f1b2d9d970871c98e5017ab9))
* review configured clients and verify duplicate identity ([a505284](https://github.com/e6qu/fun-refactor/commit/a50528414f499ce59aad61014fbf7469c3a4dc38))

## [0.53.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.52.1...fun-refactor-v0.53.0) (2026-10-06)


### Features

* finish source reviews with checked terminal answers ([#440](https://github.com/e6qu/fun-refactor/issues/440)) ([8075e69](https://github.com/e6qu/fun-refactor/commit/8075e69e67ce55994e410ece105b5423eb3da3d9))


### Tests

* verify terminal native submissions with scripted OpenCode ([25da0e1](https://github.com/e6qu/fun-refactor/commit/25da0e173288233eeb3eab2b9b56832829b0b8a7))

## [0.52.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.52.0...fun-refactor-v0.52.1) (2026-10-05)


### Performance

* avoid rebuilding recipe indexes for unchanged steps ([50dc0c9](https://github.com/e6qu/fun-refactor/commit/50dc0c9fd8678c7da3924f239a66f0d7cd0c6a0c))

## [0.52.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.51.0...fun-refactor-v0.52.0) (2026-10-05)


### Features

* audit duplicate source reads in bounded reviews ([61f0ec9](https://github.com/e6qu/fun-refactor/commit/61f0ec9ad64cf9554339bb8b1f8aea7fb3378e34))
* review concrete assertions with file identity context ([5847a50](https://github.com/e6qu/fun-refactor/commit/5847a503dd549070c874160159505ac019cf43dc))

## [0.51.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.50.0...fun-refactor-v0.51.0) (2026-10-05)


### Features

* recover discovery refusals and verify reference reviews ([0fd6436](https://github.com/e6qu/fun-refactor/commit/0fd64365cd6643dd0846092742d8f8c32d411df3))

## [0.50.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.49.2...fun-refactor-v0.50.0) (2026-10-04)


### Features

* avoid repeated source and relationships during pagination ([#427](https://github.com/e6qu/fun-refactor/issues/427)) ([3c1d200](https://github.com/e6qu/fun-refactor/commit/3c1d20089c74776a739842cba31599b6f9d6013b))
* review source packets and test a grader counterexample ([feadf1c](https://github.com/e6qu/fun-refactor/commit/feadf1cb30c416ebb0f8708b1d6395b43f59a9a7))

## [0.49.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.49.1...fun-refactor-v0.49.2) (2026-10-03)


### Tests

* audit partial source-reading work and retain review timeouts ([b1525fa](https://github.com/e6qu/fun-refactor/commit/b1525fafe19e05210b92bd43a8b6ec514a1f92a1))

## [0.49.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.49.0...fun-refactor-v0.49.1) (2026-10-03)


### Tests

* strengthen candidate graders with six proven counterexamples ([#423](https://github.com/e6qu/fun-refactor/issues/423)) ([91a41d7](https://github.com/e6qu/fun-refactor/commit/91a41d7fa66aafb263c0511eba130b6f65b5ff1f))

## [0.49.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.48.0...fun-refactor-v0.49.0) (2026-10-03)


### Features

* add isolated public test feedback to native change trials ([#420](https://github.com/e6qu/fun-refactor/issues/420)) ([c46baff](https://github.com/e6qu/fun-refactor/commit/c46baff2aa0076e83ad7accb57c1a1f07989b9e7))

## [0.48.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.47.0...fun-refactor-v0.48.0) (2026-10-02)


### Features

* compare public fr edits in native OpenCode trials ([#418](https://github.com/e6qu/fun-refactor/issues/418)) ([1e5a8a0](https://github.com/e6qu/fun-refactor/commit/1e5a8a09a24c4019fe1238f1e6691acae41a5b0f))
* grade native OpenCode changes against private behavior checks ([#416](https://github.com/e6qu/fun-refactor/issues/416)) ([7cf5a74](https://github.com/e6qu/fun-refactor/commit/7cf5a74b0969ed32897d17a303f50fac8b80e9ea))


### Fixes

* account for failed trials and split timed-out audits ([8efd760](https://github.com/e6qu/fun-refactor/commit/8efd760b96d149c28c13dc16b51fcb750999f033))

## [0.47.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.46.0...fun-refactor-v0.47.0) (2026-10-02)


### Features

* evaluate compact fr discovery and public guidance ([ff772cb](https://github.com/e6qu/fun-refactor/commit/ff772cbe483deb6cc6c765427df1eb7784dab8d7))
* support direct source reads and verified citation references ([cc814fe](https://github.com/e6qu/fun-refactor/commit/cc814fee17536f94eee8eb2148aa4b58d2484edd))
* test OpenCode with native source tools and audited explanations ([61dd432](https://github.com/e6qu/fun-refactor/commit/61dd4320e73bdda9b23ff5b86c42ac50f419a3a3))

## [0.46.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.45.0...fun-refactor-v0.46.0) (2026-10-01)


### Features

* audit agent explanations against retrieved repository source ([#410](https://github.com/e6qu/fun-refactor/issues/410)) ([fb909af](https://github.com/e6qu/fun-refactor/commit/fb909af8ada522b90efefbee512e653dc8423e0d))

## [0.45.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.44.0...fun-refactor-v0.45.0) (2026-10-01)


### Features

* rehearse guarded agent tasks through OpenCode ([#408](https://github.com/e6qu/fun-refactor/issues/408)) ([2db567f](https://github.com/e6qu/fun-refactor/commit/2db567ff649797702b4a2cb60e4d27804da34f79))

## [0.44.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.43.0...fun-refactor-v0.44.0) (2026-10-01)


### Features

* cap and measure CPU and memory across study containers ([#406](https://github.com/e6qu/fun-refactor/issues/406)) ([2134e08](https://github.com/e6qu/fun-refactor/commit/2134e08f7316b38a7bd1fe1ef4e974e777f40eb5))

## [0.43.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.42.0...fun-refactor-v0.43.0) (2026-10-01)


### Features

* measure source disclosure across agent investigations ([#404](https://github.com/e6qu/fun-refactor/issues/404)) ([ae6d915](https://github.com/e6qu/fun-refactor/commit/ae6d91532a125e53897c8ee00262dfb558a7227d))

## [0.42.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.41.2...fun-refactor-v0.42.0) (2026-10-01)


### Features

* gate provider requests and grade isolated code submissions ([#400](https://github.com/e6qu/fun-refactor/issues/400)) ([173a941](https://github.com/e6qu/fun-refactor/commit/173a94160d0829499a28317baaad2a173626e8b1))
* run budgeted agent tasks in isolated workspaces ([#402](https://github.com/e6qu/fun-refactor/issues/402)) ([6237a22](https://github.com/e6qu/fun-refactor/commit/6237a22e2f125c7bde0c462525c94d6bccbd0732))

## [0.41.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.41.1...fun-refactor-v0.41.2) (2026-09-30)


### Tests

* measure independent agent studies without hiding failures or costs ([#397](https://github.com/e6qu/fun-refactor/issues/397)) ([a541b66](https://github.com/e6qu/fun-refactor/commit/a541b66982e85c7bf432bd41ba2f1de71f3fd0b9))

## [0.41.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.41.0...fun-refactor-v0.41.1) (2026-09-30)


### Tests

* refocus the roadmap on useful, efficient agent work ([#395](https://github.com/e6qu/fun-refactor/issues/395)) ([2d9b460](https://github.com/e6qu/fun-refactor/commit/2d9b460fc8bff09dd3f7a16a770eda3998d2980c))

## [0.41.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.40.0...fun-refactor-v0.41.0) (2026-09-30)


### Features

* analyze ordered scalar unpacking and chained assignments ([#393](https://github.com/e6qu/fun-refactor/issues/393)) ([cdc17dc](https://github.com/e6qu/fun-refactor/commit/cdc17dca7ce2564cb21a1e7077e38c7cab572712))
* analyze Python literal defaults and exact signatures ([#391](https://github.com/e6qu/fun-refactor/issues/391)) ([3f19518](https://github.com/e6qu/fun-refactor/commit/3f19518ec710e8d1c6a77c727067cf380d5a64c8))
* analyze single-root Python namespace packages ([#392](https://github.com/e6qu/fun-refactor/issues/392)) ([3e89b12](https://github.com/e6qu/fun-refactor/commit/3e89b125de9418814e0fad4e71c14aa03dc18174))
* track roadmap outcomes with real Python repository acceptance ([#394](https://github.com/e6qu/fun-refactor/issues/394)) ([05fb612](https://github.com/e6qu/fun-refactor/commit/05fb612ae7974f70025e1d6208d54e5ef1e7efb8))

## [0.40.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.39.0...fun-refactor-v0.40.0) (2026-09-29)


### Features

* analyze Python short-circuit expressions and evaluation order ([#387](https://github.com/e6qu/fun-refactor/issues/387)) ([9efc931](https://github.com/e6qu/fun-refactor/commit/9efc931f2f2a3a4f42dedf965dc55d11cfdf5cdf))

## [0.39.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.38.0...fun-refactor-v0.39.0) (2026-09-29)


### Features

* resolve bounded Python module aliases and package child imports ([#385](https://github.com/e6qu/fun-refactor/issues/385)) ([6cb9db1](https://github.com/e6qu/fun-refactor/commit/6cb9db1fc7b4209c0ae2060d162667aaa049fe28))

## [0.38.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.37.0...fun-refactor-v0.38.0) (2026-09-28)


### Features

* bound model reads and isolate virtual snapshot workspaces ([#382](https://github.com/e6qu/fun-refactor/issues/382)) ([9d29d38](https://github.com/e6qu/fun-refactor/commit/9d29d3858ff7daece26d8095941aa145a095c1b8))

## [0.37.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.36.0...fun-refactor-v0.37.0) (2026-09-28)


### Features

* retain checked Boolean model comparisons across refactors ([#380](https://github.com/e6qu/fun-refactor/issues/380)) ([a8ac4fb](https://github.com/e6qu/fun-refactor/commit/a8ac4fb2664d0570d3429a4b7f7a884be7693963))

## [0.36.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.35.0...fun-refactor-v0.36.0) (2026-09-28)


### Features

* bind consumer discovery to checked changes and resumable plans ([#378](https://github.com/e6qu/fun-refactor/issues/378)) ([906318c](https://github.com/e6qu/fun-refactor/commit/906318c981b68dc592886d3a93687c883db088b5))
* deliver consumer-bound Rust structural refactors ([#379](https://github.com/e6qu/fun-refactor/issues/379)) ([1aa3620](https://github.com/e6qu/fun-refactor/commit/1aa36204c4463c41e4233c0d43dd8f51d930799f))
* gate task delivery and plan completion on behavioral checks ([#376](https://github.com/e6qu/fun-refactor/issues/376)) ([fb98e71](https://github.com/e6qu/fun-refactor/commit/fb98e7183a598dcd2e1c2df789491ec8c0808be4))

## [0.35.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.34.1...fun-refactor-v0.35.0) (2026-09-27)


### ⚠ BREAKING CHANGES

* reuse consumer lookups and invalidate them on mutation ([#373](https://github.com/e6qu/fun-refactor/issues/373))

### Features

* harden journaled recovery with host fault checks ([#370](https://github.com/e6qu/fun-refactor/issues/370)) ([9f51894](https://github.com/e6qu/fun-refactor/commit/9f51894a1061987efedd4f357229bb3e1799c1c9))
* investigate Python package flows with resumable evidence ([#372](https://github.com/e6qu/fun-refactor/issues/372)) ([e423fd2](https://github.com/e6qu/fun-refactor/commit/e423fd2d03e5d74f2efea40b6ccd20812ac1178a))
* measure unknown-target investigations across fresh agent sessions ([#375](https://github.com/e6qu/fun-refactor/issues/375)) ([1ca1aa4](https://github.com/e6qu/fun-refactor/commit/1ca1aa43af46304133a7c69512fc73087a8edf8e))


### Performance

* avoid redundant entity and receiver scans during resolution ([#374](https://github.com/e6qu/fun-refactor/issues/374)) ([a288066](https://github.com/e6qu/fun-refactor/commit/a288066c06c3e826a1bc245a08d6a1b427a9b963))
* reuse consumer lookups and invalidate them on mutation ([#373](https://github.com/e6qu/fun-refactor/issues/373)) ([3fdba43](https://github.com/e6qu/fun-refactor/commit/3fdba43036f4fac2a6e73a659c5dbf7e907c48cf))

## [0.34.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.34.0...fun-refactor-v0.34.1) (2026-09-25)


### Performance

* reduce flow cache storage overhead with measured report chunks ([#368](https://github.com/e6qu/fun-refactor/issues/368)) ([06ff94a](https://github.com/e6qu/fun-refactor/commit/06ff94aae5870be331cd6f4a4346637b620a714a))

## [0.34.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.33.0...fun-refactor-v0.34.0) (2026-09-25)


### Features

* trace imported Python flow with resumable dependencies ([#366](https://github.com/e6qu/fun-refactor/issues/366)) ([875140e](https://github.com/e6qu/fun-refactor/commit/875140ede3dbdae714ae7684f3f47a6c78f13b44))

## [0.33.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.32.0...fun-refactor-v0.33.0) (2026-09-25)


### ⚠ BREAKING CHANGES

* resume investigations with durable declaration targets ([#364](https://github.com/e6qu/fun-refactor/issues/364))

### Features

* add bounded flow explanations with semantic provenance ([#362](https://github.com/e6qu/fun-refactor/issues/362)) ([eacac5f](https://github.com/e6qu/fun-refactor/commit/eacac5ff0774f735ddb06e2f2223ee7417f19365))
* add exact evidence, scalar dataflow and resumable investigations ([#358](https://github.com/e6qu/fun-refactor/issues/358)) ([d6ef1e2](https://github.com/e6qu/fun-refactor/commit/d6ef1e29bc633eec5707853fce70ae6255f01cc0))
* add fixed-point Python flow graphs and verified analysis reuse ([#359](https://github.com/e6qu/fun-refactor/issues/359)) ([d0377ed](https://github.com/e6qu/fun-refactor/commit/d0377ed736baa9a5ead5ae888f87231491681de2))
* connect semantic origins and checked investigation evidence ([#360](https://github.com/e6qu/fun-refactor/issues/360)) ([354d9fb](https://github.com/e6qu/fun-refactor/commit/354d9fb85201a6a0678bf14e9ae7802a0c3ae02a))
* integrate compiler evidence with build and toolchain identities ([#363](https://github.com/e6qu/fun-refactor/issues/363)) ([36297fb](https://github.com/e6qu/fun-refactor/commit/36297fb18cc463cbab3f176c93f9de63537ccc20))
* resume investigations with durable declaration targets ([#364](https://github.com/e6qu/fun-refactor/issues/364)) ([da49d7a](https://github.com/e6qu/fun-refactor/commit/da49d7afbe2b38cccfc2087220d7321134786d92))
* retain checked model proofs across investigations ([#365](https://github.com/e6qu/fun-refactor/issues/365)) ([6b4fd37](https://github.com/e6qu/fun-refactor/commit/6b4fd37e818a3d5c18583e1ddb2c1cb6e30db5f4))
* solve recursive scalar flow with symbolic summaries ([#361](https://github.com/e6qu/fun-refactor/issues/361)) ([2393317](https://github.com/e6qu/fun-refactor/commit/2393317c8e30f4c645049c1ccf28edcb4f332b02))


### Fixes

* refuse ambiguous project targets ([#355](https://github.com/e6qu/fun-refactor/issues/355)) ([c22ba82](https://github.com/e6qu/fun-refactor/commit/c22ba827bc419744c136f9268f32cc8b315a2890))


### Documentation

* focus roadmap on agent analysis and planning ([#357](https://github.com/e6qu/fun-refactor/issues/357)) ([008589b](https://github.com/e6qu/fun-refactor/commit/008589bbcc79f7e0cc10cc7dff0761a3c6675c13))

## [0.32.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.31.3...fun-refactor-v0.32.0) (2026-09-23)


### Features

* bind AST definitions to text locations ([#347](https://github.com/e6qu/fun-refactor/issues/347)) ([4fdbfb8](https://github.com/e6qu/fun-refactor/commit/4fdbfb89e79ee7307dd874d51b0cfcd10a5c29f0))
* locate exact source fragments ([#352](https://github.com/e6qu/fun-refactor/issues/352)) ([e7ec8b1](https://github.com/e6qu/fun-refactor/commit/e7ec8b1d4b1799828571618f1ac13b88be14b363))
* retain text locations in agent targets ([#348](https://github.com/e6qu/fun-refactor/issues/348)) ([4e582fa](https://github.com/e6qu/fun-refactor/commit/4e582fa8199e59c8d88760169cae6bee3ca235fd))
* reveal typed source locations in Python ([#350](https://github.com/e6qu/fun-refactor/issues/350)) ([9c3121d](https://github.com/e6qu/fun-refactor/commit/9c3121dac7350dbf641f66e64521118421182429))
* type agent target locations in Python ([#349](https://github.com/e6qu/fun-refactor/issues/349)) ([a9b9692](https://github.com/e6qu/fun-refactor/commit/a9b9692a3bd084e53efe26fe6c6fd04be7c04697))


### Fixes

* bind source executable modes ([#346](https://github.com/e6qu/fun-refactor/issues/346)) ([99520d8](https://github.com/e6qu/fun-refactor/commit/99520d83b0e51f45ffdd03793f0a5567dcbce29f))
* terminate successful check descendants ([#344](https://github.com/e6qu/fun-refactor/issues/344)) ([40e030e](https://github.com/e6qu/fun-refactor/commit/40e030e26a5a440106be15bbb2fcd2e40fbd1779))
* translate bound source locations ([#351](https://github.com/e6qu/fun-refactor/issues/351)) ([b290c7d](https://github.com/e6qu/fun-refactor/commit/b290c7d5a7c357b25bcdf563c1c57d89c8eaba5a))
* verify source line ranges ([#353](https://github.com/e6qu/fun-refactor/issues/353)) ([11b8d09](https://github.com/e6qu/fun-refactor/commit/11b8d099c7cd165edb69df68e84664c356600d7f))

## [0.31.3](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.31.2...fun-refactor-v0.31.3) (2026-09-21)


### Fixes

* terminate timed-out check subprocesses ([#342](https://github.com/e6qu/fun-refactor/issues/342)) ([5dc375b](https://github.com/e6qu/fun-refactor/commit/5dc375bd53be8eb4a5beda8dc100328f534a2d55))

## [0.31.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.31.1...fun-refactor-v0.31.2) (2026-09-21)


### Performance

* cache strict spec source analysis ([#340](https://github.com/e6qu/fun-refactor/issues/340)) ([afd99a5](https://github.com/e6qu/fun-refactor/commit/afd99a5edb9bdb06facebebd7d8c225eb865d423))

## [0.31.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.31.0...fun-refactor-v0.31.1) (2026-09-21)


### Tests

* accept guided application migration ([#337](https://github.com/e6qu/fun-refactor/issues/337)) ([9805d95](https://github.com/e6qu/fun-refactor/commit/9805d95b2471c65e1bf70ec78265e270d5a64adc))

## [0.31.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.30.1...fun-refactor-v0.31.0) (2026-09-21)


### Features

* guide multi-file authored bodies ([#334](https://github.com/e6qu/fun-refactor/issues/334)) ([0b7d8ae](https://github.com/e6qu/fun-refactor/commit/0b7d8ae4057eb8050dd62e97b2185009e3f13eff))


### Tests

* accept cross-crate authored bodies ([#336](https://github.com/e6qu/fun-refactor/issues/336)) ([493041f](https://github.com/e6qu/fun-refactor/commit/493041f44db64a04fd92b80157ea4b194500355a))

## [0.30.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.30.0...fun-refactor-v0.30.1) (2026-09-21)


### Tests

* accept guided standalone CSS edit ([#331](https://github.com/e6qu/fun-refactor/issues/331)) ([30e3007](https://github.com/e6qu/fun-refactor/commit/30e30076bdf92d9cf1c711f15086508722113196))
* accept guided TSX body edit ([#333](https://github.com/e6qu/fun-refactor/issues/333)) ([660367f](https://github.com/e6qu/fun-refactor/commit/660367f26a85723770fe0e2ebee35efccb57957e))

## [0.30.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.29.0...fun-refactor-v0.30.0) (2026-09-20)


### Features

* add validated request application IR ([#321](https://github.com/e6qu/fun-refactor/issues/321)) ([252128d](https://github.com/e6qu/fun-refactor/commit/252128d96b6d71c0e7e7b20f34f21a05c00735ef))
* **application:** read validated Next.js, Express, and Go inputs ([#324](https://github.com/e6qu/fun-refactor/issues/324)) ([830b728](https://github.com/e6qu/fun-refactor/commit/830b728ee921b120672b41f3781952ce9243bce1))
* model application middleware, dependencies, service calls and component state ([#323](https://github.com/e6qu/fun-refactor/issues/323)) ([33b961e](https://github.com/e6qu/fun-refactor/commit/33b961e4789c038279a936257012d4803b70e9ac))
* read validated FastAPI application inputs ([#322](https://github.com/e6qu/fun-refactor/issues/322)) ([c93efa9](https://github.com/e6qu/fun-refactor/commit/c93efa94596f3c63d0fc9fbdb55f498daa3d873f))
* ship representative agent acceptance and SDK artifacts ([#320](https://github.com/e6qu/fun-refactor/issues/320)) ([a6c16c1](https://github.com/e6qu/fun-refactor/commit/a6c16c12e95af657328faf4b2e94952e6b261503))
* unify guided review and delivery ([#319](https://github.com/e6qu/fun-refactor/issues/319)) ([d749a88](https://github.com/e6qu/fun-refactor/commit/d749a88e7fdf4bd4c848913e72b2a8a8faee3b9e))


### Fixes

* align application audit and acceptance roadmap ([#325](https://github.com/e6qu/fun-refactor/issues/325)) ([4da7ed5](https://github.com/e6qu/fun-refactor/commit/4da7ed59bf608988464f9b2311b0b277fb771110))
* align the framework audit exclusion list with merged reader support ([06142c5](https://github.com/e6qu/fun-refactor/commit/06142c58f2a9f0c95088b422554a01e6e6f5d950))
* resolve Rust crate paths in guided upstream traces ([#326](https://github.com/e6qu/fun-refactor/issues/326)) ([7731729](https://github.com/e6qu/fun-refactor/commit/77317298e5cb505604eeff0f19bc9af574f86ec7))


### Documentation

* recount the project kernel anchors and executable cases ([0a937c3](https://github.com/e6qu/fun-refactor/commit/0a937c34b54993e8185d2de4b3b9527a36d63498))
* reset roadmap and harden agent dogfooding ([#317](https://github.com/e6qu/fun-refactor/issues/317)) ([b1e4082](https://github.com/e6qu/fun-refactor/commit/b1e40823a80041c5f738ae735bc0a557fe868019))


### Tests

* accept guided Mermaid node edit ([#330](https://github.com/e6qu/fun-refactor/issues/330)) ([295aa2c](https://github.com/e6qu/fun-refactor/commit/295aa2c841ace010b5d037e6ad8acbd9daeb4b38))
* accept guided multi-file regex rename ([#328](https://github.com/e6qu/fun-refactor/issues/328)) ([a0f55ef](https://github.com/e6qu/fun-refactor/commit/a0f55efe0824c1156c68792269e97f54b4f090fd))
* accept guided React Tailwind surface edit ([#329](https://github.com/e6qu/fun-refactor/issues/329)) ([41226d3](https://github.com/e6qu/fun-refactor/commit/41226d3bc9e93648f7035afa98b446ea1d49b1a9))

## [0.29.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.28.0...fun-refactor-v0.29.0) (2026-09-17)


### Features

* **agent:** execute reviewed guides and retain source-writing evidence ([#316](https://github.com/e6qu/fun-refactor/issues/316)) ([f0e0b71](https://github.com/e6qu/fun-refactor/commit/f0e0b7136da1fb79c8516211038d86e923ba22bc))
* complete local guide execution and matched agent evaluation ([#314](https://github.com/e6qu/fun-refactor/issues/314)) ([12ff3f2](https://github.com/e6qu/fun-refactor/commit/12ff3f2c78ac37d0e3edab75b8d4b1a486d5887a))

## [0.28.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.27.0...fun-refactor-v0.28.0) (2026-09-17)


### Features

* add generic hierarchical application transformations ([#311](https://github.com/e6qu/fun-refactor/issues/311)) ([37b35f0](https://github.com/e6qu/fun-refactor/commit/37b35f0b77529c249003cdf039227ae624f5058e))
* complete source-derived audit and guided agent validation ([#313](https://github.com/e6qu/fun-refactor/issues/313)) ([d4b8104](https://github.com/e6qu/fun-refactor/commit/d4b810469b9d5147ecdf9c0d2cfc27b0184e4a21))

## [0.27.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.26.0...fun-refactor-v0.27.0) (2026-09-16)


### Features

* add cross-language pure IR formalization and checked model correspondence ([#309](https://github.com/e6qu/fun-refactor/issues/309)) ([ef01c59](https://github.com/e6qu/fun-refactor/commit/ef01c592f7ac5bb057e26a7a24d27ec3586bedaa))

## [0.26.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.25.0...fun-refactor-v0.26.0) (2026-09-16)


### Features

* unify intent operations and agent-authored proof delivery ([#307](https://github.com/e6qu/fun-refactor/issues/307)) ([3b5b610](https://github.com/e6qu/fun-refactor/commit/3b5b610d653740c2d91f0e74f3aa0170893e85d8))

## [0.25.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.24.0...fun-refactor-v0.25.0) (2026-09-16)


### Features

* **agent:** add language-aware workflow navigation and checked delivery ([#305](https://github.com/e6qu/fun-refactor/issues/305)) ([c0669dc](https://github.com/e6qu/fun-refactor/commit/c0669dc26dd13fe4a0aeb266bba72bb3fe69d1b9))

## [0.24.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.23.0...fun-refactor-v0.24.0) (2026-09-16)


### Features

* **agent:** bind reviewed changes to intents ([#303](https://github.com/e6qu/fun-refactor/issues/303)) ([b4e5ba1](https://github.com/e6qu/fun-refactor/commit/b4e5ba115f527b26da7babc15eec93b03c724ce8))
* **agent:** compile declarative intents natively ([#301](https://github.com/e6qu/fun-refactor/issues/301)) ([27c5a84](https://github.com/e6qu/fun-refactor/commit/27c5a842db5b9140a4ea342dac4cce97e54e8803))

## [0.23.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.22.0...fun-refactor-v0.23.0) (2026-09-15)


### Features

* **agent:** add declarative structured intents ([#299](https://github.com/e6qu/fun-refactor/issues/299)) ([b60e17c](https://github.com/e6qu/fun-refactor/commit/b60e17c2e216df02a22ca96b584f1889e5c99dc1))

## [0.22.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.21.0...fun-refactor-v0.22.0) (2026-09-15)


### Features

* **agent:** add content-addressed context workspace ([#298](https://github.com/e6qu/fun-refactor/issues/298)) ([4ec9e07](https://github.com/e6qu/fun-refactor/commit/4ec9e07ad6f71b67857d7cfefa5b65613797aba8))
* **agent:** add structured Python runtime ([#297](https://github.com/e6qu/fun-refactor/issues/297)) ([68496b1](https://github.com/e6qu/fun-refactor/commit/68496b1d928c76be52fa48b620720ef59e1a746b))
* **agent:** complete reviewed change sessions ([#296](https://github.com/e6qu/fun-refactor/issues/296)) ([e6c565c](https://github.com/e6qu/fun-refactor/commit/e6c565c7ee6ea1ff97dc22d3b1dabe14aeed8264))
* close deferred agent and project boundaries ([#295](https://github.com/e6qu/fun-refactor/issues/295)) ([8d6605a](https://github.com/e6qu/fun-refactor/commit/8d6605a8f96ec7bd5285f698e15eceabfe1a9376))
* **project:** complete cross-stack agent coverage ([#293](https://github.com/e6qu/fun-refactor/issues/293)) ([b477f0f](https://github.com/e6qu/fun-refactor/commit/b477f0fb08f6f23dc5c2c8f8c191b24d2130b4c8))

## [0.21.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.20.0...fun-refactor-v0.21.0) (2026-09-14)


### Features

* **project:** disclose content-addressed project evidence ([#288](https://github.com/e6qu/fun-refactor/issues/288)) ([1f2bd22](https://github.com/e6qu/fun-refactor/commit/1f2bd224d42a3898033fcf344cb3d1acb487ff9d))
* **spec:** add agent formalization workbench ([#290](https://github.com/e6qu/fun-refactor/issues/290)) ([3ddc47e](https://github.com/e6qu/fun-refactor/commit/3ddc47e18db1e1a0af853c689d95eeefa651bef9))

## [0.20.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.19.0...fun-refactor-v0.20.0) (2026-09-14)


### Features

* **agent:** bind semantic edits to disclosure ([#285](https://github.com/e6qu/fun-refactor/issues/285)) ([3f1efc2](https://github.com/e6qu/fun-refactor/commit/3f1efc2e40d74559bd6bd2469eb505172e2631c4))

## [0.19.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.18.0...fun-refactor-v0.19.0) (2026-09-13)


### Features

* **agent:** add reviewed semantic edit plans ([#281](https://github.com/e6qu/fun-refactor/issues/281)) ([7e4981c](https://github.com/e6qu/fun-refactor/commit/7e4981cd5658f47033ef8af5d1e5fb42ae0dd967))
* **agent:** add reviewed semantic intent operations ([#280](https://github.com/e6qu/fun-refactor/issues/280)) ([bd6ffb9](https://github.com/e6qu/fun-refactor/commit/bd6ffb9b4c55353c6ce3e75c0850670c8432dbb3))
* **agent:** author checked semantic deltas ([#278](https://github.com/e6qu/fun-refactor/issues/278)) ([63d25df](https://github.com/e6qu/fun-refactor/commit/63d25df1f6b07d721ea8e4aac4eb55fa434b7755))
* **project:** add Merkle-committed progressive disclosure ([#284](https://github.com/e6qu/fun-refactor/issues/284)) ([0f5e726](https://github.com/e6qu/fun-refactor/commit/0f5e726230174525dc00cb4e7b85808b0abfbfa1))
* **project:** bound agent discovery and coalesce queries ([#283](https://github.com/e6qu/fun-refactor/issues/283)) ([4a2584f](https://github.com/e6qu/fun-refactor/commit/4a2584f1e420142daf33dd1da5a5591c6769d8fa))


### Performance

* **project:** reuse stable workspace identity ([#282](https://github.com/e6qu/fun-refactor/issues/282)) ([f371abc](https://github.com/e6qu/fun-refactor/commit/f371abc49a1e52f263502f5aca99cbc6f097d177))

## [0.18.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.17.0...fun-refactor-v0.18.0) (2026-09-12)


### Features

* **agent:** add checked semantic IR SDK ([#277](https://github.com/e6qu/fun-refactor/issues/277)) ([898a309](https://github.com/e6qu/fun-refactor/commit/898a3097bac062736ecf663bb463094e108251f0))
* **agent:** add revision-bound task bundles ([#273](https://github.com/e6qu/fun-refactor/issues/273)) ([3f020e5](https://github.com/e6qu/fun-refactor/commit/3f020e5b0815302066ca8bc0ab411ea63b2f4efd))
* **agent:** add source-free semantic model and authoring ([#276](https://github.com/e6qu/fun-refactor/issues/276)) ([12fd8d9](https://github.com/e6qu/fun-refactor/commit/12fd8d962b635ee477c3b7402296105804934f14))
* **agent:** execute reviewed task changes ([#275](https://github.com/e6qu/fun-refactor/issues/275)) ([75229aa](https://github.com/e6qu/fun-refactor/commit/75229aaa903d1ef9f6c484593c6d255b8cea9ffc))

## [0.17.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.16.0...fun-refactor-v0.17.0) (2026-09-11)


### Features

* add a verified change delivery workflow ([#271](https://github.com/e6qu/fun-refactor/issues/271)) ([a289d66](https://github.com/e6qu/fun-refactor/commit/a289d6683768831c3235e49f5bf9708d0c85cf66))
* **agent:** add context protocol v3 workflows ([#267](https://github.com/e6qu/fun-refactor/issues/267)) ([dfa01ee](https://github.com/e6qu/fun-refactor/commit/dfa01ee9e1e7ea9fd6346e425a0f62b1240b0b8f))
* **agent:** simplify high-level fr workflows ([#269](https://github.com/e6qu/fun-refactor/issues/269)) ([2a522ea](https://github.com/e6qu/fun-refactor/commit/2a522ea947eff68c5c6a65413a91ff30f7ac680f))
* **project:** batch bounded snapshot queries ([#270](https://github.com/e6qu/fun-refactor/issues/270)) ([020e1d7](https://github.com/e6qu/fun-refactor/commit/020e1d79284489b57ce6a2067db3970d1acd1eec))
* **wasm:** add checked browser transaction history ([#272](https://github.com/e6qu/fun-refactor/issues/272)) ([00dcc1d](https://github.com/e6qu/fun-refactor/commit/00dcc1dd9c37cbd10e217f60bb24ebac58353803))

## [0.16.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.15.0...fun-refactor-v0.16.0) (2026-09-10)


### Features

* add the Lean adoption kit ([#264](https://github.com/e6qu/fun-refactor/issues/264)) ([59a4525](https://github.com/e6qu/fun-refactor/commit/59a4525a2090351e3b78750940b928a778ec019c))
* **agent:** add context protocol v2 ([#261](https://github.com/e6qu/fun-refactor/issues/261)) ([0dd19b0](https://github.com/e6qu/fun-refactor/commit/0dd19b05cad78853b5ec2a5ca91554c613201c27))
* build the agent-ready verified refactoring foundation ([#259](https://github.com/e6qu/fun-refactor/issues/259)) ([31a75d7](https://github.com/e6qu/fun-refactor/commit/31a75d7800b5b44d12cc59b03b0fac6bf52bf3d3))
* complete durable Git workspace lifecycle ([#263](https://github.com/e6qu/fun-refactor/issues/263)) ([3d9a92b](https://github.com/e6qu/fun-refactor/commit/3d9a92b19f32fc27c670f6b4faeac695ae3976ed))
* generalize structural authoring ([#262](https://github.com/e6qu/fun-refactor/issues/262)) ([499d7a2](https://github.com/e6qu/fun-refactor/commit/499d7a25599e90b3e2762f41f6b488e5b2bfd899))
* **project:** add framework semantic model ([#265](https://github.com/e6qu/fun-refactor/issues/265)) ([cbd741b](https://github.com/e6qu/fun-refactor/commit/cbd741b40b002090d5783f76f8665382439ec403))
* **project:** add verified feature migration ([#266](https://github.com/e6qu/fun-refactor/issues/266)) ([a03bac5](https://github.com/e6qu/fun-refactor/commit/a03bac5d5fbd5d318d9294eed2f080c6585bb23f))

## [0.15.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.14.0...fun-refactor-v0.15.0) (2026-09-05)


### Features

* **recipe:** format recipe trees atomically ([#252](https://github.com/e6qu/fun-refactor/issues/252)) ([e17a594](https://github.com/e6qu/fun-refactor/commit/e17a594ab6b1454c563667d4e18956da4e1ea6d8))
* **recipe:** preserve formatter comment context ([#250](https://github.com/e6qu/fun-refactor/issues/250)) ([f52ee8b](https://github.com/e6qu/fun-refactor/commit/f52ee8bcbbbd0c66091401f7fe4b0686a8134451))
* **spec:** check explicit signature maps ([#255](https://github.com/e6qu/fun-refactor/issues/255)) ([1e724d0](https://github.com/e6qu/fun-refactor/commit/1e724d00f28e369ca8e7af229944072b03f16939))
* **spec:** check Lean source anchors ([#253](https://github.com/e6qu/fun-refactor/issues/253)) ([93d34f7](https://github.com/e6qu/fun-refactor/commit/93d34f73fff028eba4cf79d794954dc3cb23e210))
* **spec:** require robust signature maps ([#256](https://github.com/e6qu/fun-refactor/issues/256)) ([24f3c20](https://github.com/e6qu/fun-refactor/commit/24f3c20a2edeec8ae7ab2fb8cdea936ab47643b2))
* **spec:** sync stale Lean anchors ([#254](https://github.com/e6qu/fun-refactor/issues/254)) ([794f308](https://github.com/e6qu/fun-refactor/commit/794f3081ec0ac7d0fc705bbca97e8bbd611345fd))
* **spec:** verify strict Lean packages ([#257](https://github.com/e6qu/fun-refactor/issues/257)) ([894fc28](https://github.com/e6qu/fun-refactor/commit/894fc28a9ddfb8d0f3912c0c99b53b1996a006ac))


### Fixes

* **lean:** carry temporary collection updates ([#258](https://github.com/e6qu/fun-refactor/issues/258)) ([02b37bf](https://github.com/e6qu/fun-refactor/commit/02b37bf408e2debf74507606f6986e8f07c61962))

## [0.14.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.13.0...fun-refactor-v0.14.0) (2026-09-04)


### Features

* **recipe:** name contract steps ([#247](https://github.com/e6qu/fun-refactor/issues/247)) ([48eac0b](https://github.com/e6qu/fun-refactor/commit/48eac0bc1ef9185acfa85f17ac5484d1111a963b))

## [0.13.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.12.0...fun-refactor-v0.13.0) (2026-09-04)


### Features

* **recipe:** assert each step ([#245](https://github.com/e6qu/fun-refactor/issues/245)) ([7cd39f5](https://github.com/e6qu/fun-refactor/commit/7cd39f582de813c9d3b044383c81d1a7b9351b9d))

## [0.12.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.11.0...fun-refactor-v0.12.0) (2026-09-03)


### Features

* **recipe:** assert selected actions ([#243](https://github.com/e6qu/fun-refactor/issues/243)) ([36a31ea](https://github.com/e6qu/fun-refactor/commit/36a31ea51317ec3d2e6de478c5017a44af7c5f64))

## [0.11.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.10.0...fun-refactor-v0.11.0) (2026-09-03)


### Features

* **recipe:** replay settled renames ([#241](https://github.com/e6qu/fun-refactor/issues/241)) ([42131aa](https://github.com/e6qu/fun-refactor/commit/42131aae770b2d8935450cfd78b93004fea2d427))
* **recipe:** run recipe files as workspace transactions ([#238](https://github.com/e6qu/fun-refactor/issues/238)) ([4018362](https://github.com/e6qu/fun-refactor/commit/4018362bc8aaf7c9e8758f1901387a732f3104b7))


### Fixes

* **imports:** preserve hidden Rust import uses ([#239](https://github.com/e6qu/fun-refactor/issues/239)) ([d23c0ac](https://github.com/e6qu/fun-refactor/commit/d23c0acefa72b25308aabf83c86d4d4762d0d173))


### Performance

* **graph:** cache workspace call graphs ([#236](https://github.com/e6qu/fun-refactor/issues/236)) ([0e7aa64](https://github.com/e6qu/fun-refactor/commit/0e7aa64530efc6ba00d35920d07b88961474dcb3))
* **mentions:** cache parsed textual spans ([#240](https://github.com/e6qu/fun-refactor/issues/240)) ([2bacb32](https://github.com/e6qu/fun-refactor/commit/2bacb32f6bd61f91c8b378ac1d4b6c16e225f143))

## [0.10.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.9.4...fun-refactor-v0.10.0) (2026-09-03)


### Features

* **graph:** trace lexical callable values ([#235](https://github.com/e6qu/fun-refactor/issues/235)) ([3a6c1ec](https://github.com/e6qu/fun-refactor/commit/3a6c1ec23ea74632307d00fcc78fcaddd4cf5fb5))
* **inline:** substitute around literal data ([#230](https://github.com/e6qu/fun-refactor/issues/230)) ([472752d](https://github.com/e6qu/fun-refactor/commit/472752db9be05014b4cc1a8aadd91e24d4c3141c))
* **inline:** substitute resolved parameter references ([#231](https://github.com/e6qu/fun-refactor/issues/231)) ([a1b3602](https://github.com/e6qu/fun-refactor/commit/a1b3602e7f1d756ceffb95705c24d5980157aa41))


### Fixes

* **inline:** refuse parameter field-name collisions ([#227](https://github.com/e6qu/fun-refactor/issues/227)) ([caae510](https://github.com/e6qu/fun-refactor/commit/caae510099a1b72fdd07bf24dc866f9d44cf17ca))
* **inline:** refuse Rust struct shorthand ([#224](https://github.com/e6qu/fun-refactor/issues/224)) ([d049d8e](https://github.com/e6qu/fun-refactor/commit/d049d8e0e38553c573012ce2a482bbc830841ca2))
* **inline:** refuse substitutions inside character literals ([#229](https://github.com/e6qu/fun-refactor/issues/229)) ([5cfafab](https://github.com/e6qu/fun-refactor/commit/5cfafab64d42b9661b9882fc0bead52ed6a05e62))
* **inline:** refuse substitutions inside literals ([#228](https://github.com/e6qu/fun-refactor/issues/228)) ([47c53c4](https://github.com/e6qu/fun-refactor/commit/47c53c4edf55478ad54419f59d1bcc15d754a006))
* **inline:** refuse TypeScript object shorthand ([#225](https://github.com/e6qu/fun-refactor/issues/225)) ([ba24020](https://github.com/e6qu/fun-refactor/commit/ba24020679dc3f79567e053cc720f2e09aa9d406))
* **inline:** refuse TypeScript object shorthand calls ([#226](https://github.com/e6qu/fun-refactor/issues/226)) ([80f9416](https://github.com/e6qu/fun-refactor/commit/80f9416edc45945bd949bd6611853e3bd5f6f3b2))
* **lean:** resolve chained branch bindings ([#234](https://github.com/e6qu/fun-refactor/issues/234)) ([5a98387](https://github.com/e6qu/fun-refactor/commit/5a983871956ea999224e6c682b7e679558f55c26))
* **signature:** refuse changes through expansions ([#222](https://github.com/e6qu/fun-refactor/issues/222)) ([d565ec9](https://github.com/e6qu/fun-refactor/commit/d565ec923fe9db7f0f796482aceebbfb991c66a5))

## [0.9.4](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.9.3...fun-refactor-v0.9.4) (2026-09-01)


### Fixes

* **signature:** refuse positional changes after keywords ([#220](https://github.com/e6qu/fun-refactor/issues/220)) ([ade1077](https://github.com/e6qu/fun-refactor/commit/ade1077b6f579aaa652205904c3ecd88b58e1861))

## [0.9.3](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.9.2...fun-refactor-v0.9.3) (2026-09-01)


### Fixes

* **inline:** refuse shadowed closure parameters ([#218](https://github.com/e6qu/fun-refactor/issues/218)) ([4fdf63a](https://github.com/e6qu/fun-refactor/commit/4fdf63a69530a414ade40f1449fa057582bf2ee4))
* **inline:** refuse unsupported substitutions ([#219](https://github.com/e6qu/fun-refactor/issues/219)) ([6076f6a](https://github.com/e6qu/fun-refactor/commit/6076f6a52e8a5dcc7633d7072cd7c42c2d5c6709))


### Tests

* **imports:** dogfood self cleanup plan ([#213](https://github.com/e6qu/fun-refactor/issues/213)) ([db220f6](https://github.com/e6qu/fun-refactor/commit/db220f67fefd9901d4bd90790875b80f40d8feba))
* **inline:** cover mutable Rust receivers ([#216](https://github.com/e6qu/fun-refactor/issues/216)) ([d9456c6](https://github.com/e6qu/fun-refactor/commit/d9456c67cad5b83bbd27d1ada87b369e4bafb0b9))
* **inline:** cover Rust method receivers ([#215](https://github.com/e6qu/fun-refactor/issues/215)) ([09fff5f](https://github.com/e6qu/fun-refactor/commit/09fff5f9b21a92958086b7106529c44daf9c00ea))
* **inline:** cover typed Rust receivers ([#217](https://github.com/e6qu/fun-refactor/issues/217)) ([dd0dfcb](https://github.com/e6qu/fun-refactor/commit/dd0dfcbe819328d8aa0a48741d12638f8e113358))

## [0.9.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.9.1...fun-refactor-v0.9.2) (2026-09-01)


### Fixes

* **inline:** substitute Rust method receivers ([#212](https://github.com/e6qu/fun-refactor/issues/212)) ([1abc39a](https://github.com/e6qu/fun-refactor/commit/1abc39a1fb6cbb6cfa0d13f6644a3a6b747c7f39))


### Tests

* **kernels:** audit self extraction edits ([#209](https://github.com/e6qu/fun-refactor/issues/209)) ([741163a](https://github.com/e6qu/fun-refactor/commit/741163a59bcb09ff325dccb1c198d23af0e9ae8e))
* **kernels:** audit self inline edits ([#211](https://github.com/e6qu/fun-refactor/issues/211)) ([bc7c325](https://github.com/e6qu/fun-refactor/commit/bc7c325f75e966e896eb1b7a2c1dbc7f499a3fb4))

## [0.9.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.9.0...fun-refactor-v0.9.1) (2026-09-01)


### Tests

* **kernels:** audit self move edits ([#207](https://github.com/e6qu/fun-refactor/issues/207)) ([72892c4](https://github.com/e6qu/fun-refactor/commit/72892c4a85b0d9c5be689a4403d3a83c536965ef))

## [0.9.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.8.3...fun-refactor-v0.9.0) (2026-09-01)


### Features

* **kernels:** check byte-native positions ([#205](https://github.com/e6qu/fun-refactor/issues/205)) ([67be33e](https://github.com/e6qu/fun-refactor/commit/67be33edaee8e577996d7af54482f2cbbc21e857))


### Tests

* **kernels:** audit self signature edits ([#204](https://github.com/e6qu/fun-refactor/issues/204)) ([b3c9105](https://github.com/e6qu/fun-refactor/commit/b3c910504ded67be3f765205208ffff2f6066c56))
* **kernels:** dogfood edit plans on fr ([#202](https://github.com/e6qu/fun-refactor/issues/202)) ([39ff80f](https://github.com/e6qu/fun-refactor/commit/39ff80fa42e7f4185769b07b04459dbb4cefb021))

## [0.8.3](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.8.2...fun-refactor-v0.8.3) (2026-08-31)


### Fixes

* keep Python reassignments live ([#199](https://github.com/e6qu/fun-refactor/issues/199)) ([e169e91](https://github.com/e6qu/fun-refactor/commit/e169e9181a733c71d920f624d8896902e70485c0))

## [0.8.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.8.1...fun-refactor-v0.8.2) (2026-08-31)


### Tests

* name the column where a `do`-level `else` stops belonging to its own `if` ([#197](https://github.com/e6qu/fun-refactor/issues/197)) ([95f7ba9](https://github.com/e6qu/fun-refactor/commit/95f7ba9d6888794d71afd2a626d699ed754a6e9b))

## [0.8.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.8.0...fun-refactor-v0.8.1) (2026-08-31)


### Build

* a parse table has no readable diff, and saying so lets a review load ([#195](https://github.com/e6qu/fun-refactor/issues/195)) ([2803d35](https://github.com/e6qu/fun-refactor/commit/2803d353c7a53b91e438420d4dc97f7554d7a7f6))

## [0.8.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.7.0...fun-refactor-v0.8.0) (2026-08-31)


### Features

* Lean is a source as well as a target, and the two lists meet again ([#192](https://github.com/e6qu/fun-refactor/issues/192)) ([dfb4a48](https://github.com/e6qu/fun-refactor/commit/dfb4a48625a86878a63c8781dce9f542dea62bda))

## [0.7.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.6.0...fun-refactor-v0.7.0) (2026-08-31)


### Features

* Lean is a translate target, and the reader and writer lists part ([#191](https://github.com/e6qu/fun-refactor/issues/191)) ([623abea](https://github.com/e6qu/fun-refactor/commit/623abeacf3c0e9583fba1ec49d341d6099da819f))


### Documentation

* a plan for specs in Lean, and four headings that had stopped being true ([#189](https://github.com/e6qu/fun-refactor/issues/189)) ([7d4f6f4](https://github.com/e6qu/fun-refactor/commit/7d4f6f419b2f4170b9dcf17f619fec91a013823d))

## [0.6.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.5.2...fun-refactor-v0.6.0) (2026-08-30)


### Features

* Lean 4, the nineteenth language, read but not yet written ([#187](https://github.com/e6qu/fun-refactor/issues/187)) ([5c61ab9](https://github.com/e6qu/fun-refactor/commit/5c61ab9cc738bac2dabdda76a70dd9393cc385ac))

## [0.5.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.5.1...fun-refactor-v0.5.2) (2026-08-30)


### Fixes

* a group that lost its own symbol, and the sample that hid it ([#185](https://github.com/e6qu/fun-refactor/issues/185)) ([fc393a4](https://github.com/e6qu/fun-refactor/commit/fc393a4f0dabbe09b6d6f8ad6b9a07a8922ba94c))

## [0.5.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.5.0...fun-refactor-v0.5.1) (2026-08-30)


### Refactoring

* the passive goes, and so does the rule that missed most of it ([#183](https://github.com/e6qu/fun-refactor/issues/183)) ([08bb3db](https://github.com/e6qu/fun-refactor/commit/08bb3db9a2906fe2ac74a30554c4412974fe4bb5))

## [0.5.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.4.0...fun-refactor-v0.5.0) (2026-08-30)


### Features

* every target extracts a region that returns, and no comment speaks passively ([#181](https://github.com/e6qu/fun-refactor/issues/181)) ([027ec5f](https://github.com/e6qu/fun-refactor/commit/027ec5f6479942e6920de1c7804db142878812f6))

## [0.4.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.3.0...fun-refactor-v0.4.0) (2026-08-28)


### Features

* extract a region that returns, in the targets that can say it ([#178](https://github.com/e6qu/fun-refactor/issues/178)) ([565540e](https://github.com/e6qu/fun-refactor/commit/565540e69ea63a6254517191389baf18ba1feedd))

## [0.3.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.2.2...fun-refactor-v0.3.0) (2026-08-28)


### Features

* fr tells an agent what a recipe may say, and four defects it found ([#175](https://github.com/e6qu/fun-refactor/issues/175)) ([b51038d](https://github.com/e6qu/fun-refactor/commit/b51038d5d68cb2be82023eb863b6d46c14cfb078))

## [0.2.2](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.2.1...fun-refactor-v0.2.2) (2026-08-28)


### Fixes

* four defects fr found in fr ([#173](https://github.com/e6qu/fun-refactor/issues/173)) ([7ad30a1](https://github.com/e6qu/fun-refactor/commit/7ad30a1636d5e395ce908696c7ddd94fa6b3c386))

## [0.2.1](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.2.0...fun-refactor-v0.2.1) (2026-08-28)


### Fixes

* name an archive from the version, and leave the tag alone ([#172](https://github.com/e6qu/fun-refactor/issues/172)) ([e7e2a13](https://github.com/e6qu/fun-refactor/commit/e7e2a1326e777d284913ef910c61d0d44158fc54))
* the release ships all five artifacts, and names them properly ([#170](https://github.com/e6qu/fun-refactor/issues/170)) ([7045923](https://github.com/e6qu/fun-refactor/commit/704592396eb7b15b51d763818470a31ad9a2de3b))

## [0.2.0](https://github.com/e6qu/fun-refactor/compare/fun-refactor-v0.1.0...fun-refactor-v0.2.0) (2026-08-27)


### Features

* tagged releases with built binaries, and 11,413 fewer lines of comment ([#167](https://github.com/e6qu/fun-refactor/issues/167)) ([e7cd2a5](https://github.com/e6qu/fun-refactor/commit/e7cd2a5a9d2bb035f666cd3dac4f604e0460583e))


### Fixes

* the first release threw before it built anything ([#168](https://github.com/e6qu/fun-refactor/issues/168)) ([b0401d0](https://github.com/e6qu/fun-refactor/commit/b0401d0c7ede66094dd641b818d7c822a4a0d524))
