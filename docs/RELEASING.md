# 公开仓库与发布包

公开仓库为 https://github.com/qia7767/PaperBridge 。GitHub 已发布正式版为 `v0.3.1`（2026-12-12）；当前本地修复包的应用版本为 `0.3.2`（2026-12-13），尚未上传。旧版标签保留供回退。

## 分开保存

1. **Git 仓库**：源代码、Cargo.lock、构建脚本、翻译源与生成文件、测试、许可证、说明。不要提交运行时、模型、缓存、下载残片、个人配置与历史。
2. **GitHub Releases**：Windows x64 Core ZIP、可选标准便携 ZIP、校验文件、版本说明；同时提供对应源码。标准便携版含 OCR／文档运行时，不含大型翻译模型。
3. **模型**：默认在模型管理中从官方固定版本下载，使用已有 SHA-256 校验与断点续传。保留官方许可证链接。需要完全离线时，由用户单独下载匹配模型和后端，放入文档规定的位置。

GitHub 每个 Release 附件必须小于 2 GiB；7B GGUF 通常超过此上限。不要把多 GB 模型塞进源码历史或默认包，也没有必要为官方已托管的模型增加 Git LFS 副本。

官方依据：
https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases
https://docs.github.com/en/repositories/working-with-files/managing-large-files/about-large-files-on-github

## 本地准备

先按 [BUILD.md](../BUILD.md) 验证并构建**未启用 test-harness** 的正式 EXE。

```powershell
python scripts/package_release.py --version 0.3.1 --binary path/to/paperbridge-ui.exe --native-notices path/to/native-notices --dependency-sources path/to/PaperBridge-0.3.1-rust-dependency-sources.zip --candidate --out ../releases/rc1
```

脚本生成允许列表内的干净源码目录、源码 ZIP、Core ZIP、模型清单、逐文件清单与 SHA256SUMS。它拒绝源码符号链接、超大文件、常见密钥与个人配置文件，不会从当前安装目录整体复制。Core ZIP 明确不包含本地 OCR／文档运行时，不应称为全离线版。

使用以下命令记录实际 Windows 目标的普通／构建依赖，并收集精确版本的许可与对应源码。

```powershell
cargo tree --locked --target x86_64-pc-windows-msvc --edges normal,build --prefix none --format '{p}' --manifest-path src-tauri/Cargo.toml > ../windows-dependencies.txt
python scripts/native_inventory.py --target-tree ../windows-dependencies.txt --supplemental-notices path/to/upstream-notices --out ../native-notices --sources-out ../PaperBridge-0.3.1-rust-dependency-sources.zip
```

`--supplemental-notices` 按 `crate名-版本/` 保存 crate 包遗漏的上游许可及 `PROVENANCE.json`。上游 Git 修订以 crate 的 `.cargo_vcs_info.json` 为准。`--candidate` 要求原生许可清单无缺项、提供精确依赖源码 ZIP，并检查公开 EXE 未开启开发接口；它不等于数字签名或实机兼容性认证。

Core 发布应同时提供 Core ZIP、应用源码 ZIP、精确依赖源码 ZIP、`SHA256SUMS.txt`，并附带 `models.json` 与发布说明。依赖源码独立存放在 Release 中，不进入应用源码 Git 历史。Core 包内的 `SOURCES.txt` 说明对应关系。

若需标准便携版，先在新虚拟环境构建运行时并生成第三方清单：

```powershell
python scripts/runtime_inventory.py --toc engine/build/PaperBridge-runtime/PYZ-00.toc --analysis engine/build/PaperBridge-runtime/Analysis-00.toc --supplemental-notices path/to/upstream-notices --out ../runtime-notices
```

使用构建运行时的同一 Python 执行此脚本。补齐报告中的未决许可证、原始版权与对应源码材料；确认没有多余的开发组件或个人数据。随后：

```powershell
python scripts/package_release.py --version 0.3.1 --binary path/to/paperbridge-ui.exe --runtime engine/dist/PaperBridge-runtime --runtime-notices ../runtime-notices --out ../releases/standard-review
```

不使用 `--candidate` 时包名带有 `DRAFT`。完整候选包还需传入 `--runtime-sources`、原生依赖许可与源码；运行时 `release-review.json` 必须记录源码、模型来源、原生库及离线测试核验结果。详见 [RUNTIME_BUILD.md](RUNTIME_BUILD.md)。不要直接打包个人安装目录：它可能含记录、已安装模型及下载缓存。

## 首次公开

当前 Tauri 版与旁边的旧 ClicknTranslate 仓库是不同源码树；旧仓库的未提交改动必须保留，不应覆盖或推送回上游。当前源码建立本地 `main` 基线后，用干净的源码导出与清单核对内容。新建空的 GitHub 公开仓库时不要提前添加不同许可证。首次发布时建立新的空仓库，核对远程地址与账号后上传；后续发布沿用该仓库：

```powershell
git remote add origin https://github.com/qia7767/PaperBridge.git
git push -u origin main
git tag v0.1.0-rc.1
git push origin v0.1.0-rc.1
```

在 GitHub 创建 Draft Release，选择标签并粘贴 [发布说明](RELEASE_NOTES.md)。上传已审阅的 ZIP 和 SHA256SUMS，检查下载后解压、首次运行、无网络提示、设置与数据目录权限。确认包中不含凭据、个人词条、日志和下载残片，再切换为公开预发布。数字签名尚未配置，不能把本地构建描述为已签名或受 Windows 信任。

## 验证边界

无桌面操作测试包含原生单元测试、隔离目录中的文件／上下文回归和无头浏览器的界面／语言检查。自动间隔翻译的播放／暂停图标已在四种语言、浅色／深色模式及重排工具栏后执行点击回归；记住位置的恢复逻辑已优先于实时翻译的选区旁自动定位。

三类小窗共用关闭保存顺序，按类型保存最后关闭窗口的位置及选项；同类多个窗口互不覆盖正在运行的状态。全局立即截图翻译默认 `Ctrl+Alt+Enter`，作用范围可选最后操作或全部实时小窗；局部 `Ctrl+Enter` 保持三类统一。隔离回归验证了多会话路由、状态保存、上下文连续与刷新清空，但多窗口全局快捷键及区域截图仍须实机验收。

这些检查不能代替实际显卡后端、不同 DPI、多显示器、游戏覆盖层、第三方应用取词、屏幕取色和干净 Windows 安装的实机验收。本轮在独立配置中检查了真实小窗外框，用户确认边框与缩放正常；没有为测试加载大型翻译模型。合成图片的 RapidOCR 与文档运行时已通过隔离测试。硬件功能仍需实机验收。不要在内存不足的机器上用 CPU 加载 7B 模型。

正式版在完成相同的许可与源码检查后，以 `--candidate --stable` 生成正式包标签；GitHub Release 使用 `draft=false`、`prerelease=false`，并标记为 Latest。
