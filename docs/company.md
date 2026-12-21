# 在公司用 kit（Windows 第一天）

從安裝到第一次送出修改，照順序做一次就會了。Mac、Linux 的步驟一樣，只有安裝那一步不同（看 INSTALL.md）。

## 0. 先準備好

- **Git for Windows**：沒裝的話，kit 的安裝會停下來叫你先裝。
- **Rust 的編譯工具**：kit 是一個執行檔（kit-rs），公司不下載編好的，每台從原始碼自己編（下面第 1 節）。要裝 Rust（`rustup`）和它在 Windows 要的 C++ 編譯工具，跟從原始碼編 Herdr 用的是同一套。編的時候 cargo 要從 crates.io 抓套件的原始碼。
- **登得進公司的 Gitea**：先自己用 git clone 一次團隊來源的 repo，確定不會卡在帳號密碼。
  kit 跑 git 時會關掉帳號密碼的視窗（背景同步不能卡住），沒先登入好的話只會看到「沒辦法 clone」和 git 的錯誤訊息。
- **git 的名字和公司信箱**（沒設的話送出時 commit 會失敗）：

      git config --global user.name "你的名字"
      git config --global user.email 你的公司信箱

  團隊的 kit.yaml 有寫 `author_domains` 的話，信箱不是公司網域就送不出去。
- **先給 IT 看一下**：kit 在 Windows 上，每次 Claude 開啟時會讀 `claude.exe` 的環境變數（讀它的記憶體）。防毒或監控軟體可能會注意到。
  做什麼、怎麼關，寫在最後的「給 IT 的說明」。

## 1. 裝 kit

先在 PowerShell 打這兩行，看公司電腦讓不讓跑 PowerShell 腳本：

    Get-ExecutionPolicy -List
    $ExecutionContext.SessionState.LanguageMode

- `MachinePolicy` 或 `UserPolicy` 是 `AllSigned`：kit 跑不起來，要找 IT。
- 第二行不是 `FullLanguage`（例如 `ConstrainedLanguage`）：kit 也跑不起來，要找 IT。

把公司的 agentkit repo clone 下來，在那個資料夾裡**整段一次貼上**（先從原始碼編 kit-rs、複製到 kit 的資料夾，再裝；不下載任何編好的執行檔；裝和更新都是這一段）：

    Set-Location rs
    cargo build --release --locked
    $lib = if ($env:AGENTKIT_HOME) { "$env:AGENTKIT_HOME\lib" } else { "$env:LOCALAPPDATA\Programs\agentkit\lib" }; New-Item -ItemType Directory -Force $lib | Out-Null
    Get-ChildItem $lib -Filter 'kit-rs.old*.exe' | Remove-Item -Force -ErrorAction SilentlyContinue
    if (Test-Path "$lib\kit-rs.exe") { Rename-Item "$lib\kit-rs.exe" "kit-rs.old.$(Get-Random).exe" }
    Copy-Item target\release\kit-rs.exe "$lib\kit-rs.exe"
    New-Item -Force "$lib\kit-rs.build" | Out-Null
    Set-Location ..
    powershell -NoProfile -ExecutionPolicy Bypass -File windows\install.ps1

kit-rs 會記住它是從哪個 commit 編的，kit 只跑跟自己同一個 commit 的 kit-rs：所以一定是 clone 現在的版本編、編完馬上裝，中間不要 `git pull`。
正在用的 kit-rs.exe 不能覆蓋，所以先改名放旁邊（Windows 准許改名執行中的檔），下次再刪。
`kit-rs.build` 告訴 kit「這台自己編 kit-rs」：之後 `kit self-update` 會自己從原始碼編新版（見「更新」）。

Linux（例如連到的公司 Linux）：在 clone 裡 `cd rs && cargo build --release --locked && d=${AGENTKIT_HOME:-$HOME/.local/share/agentkit} && mkdir -p "$d" && cp target/release/kit-rs "$d/kit-rs.new" && mv -f "$d/kit-rs.new" "$d/kit-rs" && : > "$d/kit-rs.build" && cd .. && sh unix/install.sh`（先複製成 `.new` 再換名：正在跑的 kit-rs 不能直接覆蓋）。

裝的時候印「kit-rs 用這裡已有的這一版（例如自己編的）」是對的：用的就是剛剛編的那支。

不用管理員權限。**開一個新的終端機**，打 `kit --version` 有出現版本就好了。
已經開著的終端機程式要**整個關掉重開**，不然它裡面的分頁找不到 `kit`。

## 2. 接上團隊的來源

    kit init <團隊來源的網址>

kit 會把來源 clone 到 `%USERPROFILE%\agentkit\<來源名字>`，再把團隊必備的規則、skill、MCP 裝進你有的工具（Claude Code、Codex、omp）。
之後你要改的檔案，就是這個資料夾裡的。

## 3. 畫面程式和其他主機

kit 沒有畫面，這份說明都用指令做。終端機程式裡的 kit 面板，看那個程式的設定說明。

**每台要跑 agent 的電腦或主機都要裝 kit**：例如連到公司 Linux 開 agent 的話，那台也要裝 kit（`sh unix/install.sh`）並 `kit init`。

## 4. 第一次修改並送出

1. 到來源的資料夾（`%USERPROFILE%\agentkit\<來源名字>`），改一個 skill 的檔案（例如 `skills\<名字>\SKILL.md`），存檔。
2. 打 `kit push --to <來源名字>`。
3. kit 會先跑 `kit check`（格式、引用、不該公開的字），有問題就什麼都不送，照訊息改好再送。
4. 過了就開一個 `kit/...` 分支推到 Gitea，並開 PR：
   - 有 Gitea token 的話，會直接印出 PR 的網址。
   - 沒有 token 的話，會印出一個網址，點進去自己按「建立 PR」。
5. 等 PR 被合併。**送出後，你改的檔案會從本機搬到那個分支上**，所以來源資料夾裡暫時看不到你的修改；合併後打 `kit sync` 就會回來。

想先看會送什麼，不真的送：

    kit push --to <來源名字> --dry-run

## 5. Gitea token（讓 kit 自動開 PR，可以不設）

1. 在 Gitea 右上角的頭像 → 設定 → 應用程式，產生一個 token（權限要能讀寫 repository）。
2. 在 PowerShell 打下面這行，貼上 token 按 Enter（不要用記事本存，記事本會存成 `gitea-token.txt`，kit 讀不到）：

       $t = Read-Host 'token'; mkdir -Force "$env:USERPROFILE\.config\agentkit" | Out-Null; Set-Content -NoNewline "$env:USERPROFILE\.config\agentkit\gitea-token" $t

   檔案會在 `%USERPROFILE%\.config\agentkit\gitea-token`，裡面只有 token 一行。

不要把 token 貼到聊天、文件或 commit 裡。也可以用環境變數 `KIT_GITEA_TOKEN`。

**token 只會送到你信得過的 Gitea**：團隊來源的 `kit.yaml` 的 `allowed_hosts` 有列 Gitea 主機，或你設了 `KIT_GITEA_API`（下面），kit 才會用 token 開 PR。
兩個都沒有的話，kit 不送 token，只印出 PR 的網址讓你自己按。

**Gitea 不是 `https://主機`（預設 443 埠）的話**：kit 自己猜的網址會錯（PR 開不起來、印出來的連結也打不開）。
先設環境變數 `KIT_GITEA_API`，例如 `http://主機:3000/api/v1`：

    [Environment]::SetEnvironmentVariable('KIT_GITEA_API', 'http://主機:3000/api/v1', 'User')

設完一樣要開新的終端機（終端機程式要整個關掉重開）。

## 6. 團隊的來源和自己的來源

每個來源的 `kit.yaml` 寫清楚送出的方式，kit 不用猜：

| `kit.yaml` | 送出時 | 用在 |
|---|---|---|
| `push: pr`（不寫就是這個） | 開 `kit/...` 分支，推到 `origin`，開 PR 等人審 | 團隊放在 Gitea 的來源 |
| `push: direct` | 直接 commit 到現在的分支，推到它所有的 remote，不開 PR | 只有你自己用的來源（第一次要自己 `git push` 過；本機和遠端不一致時會擋下來） |

同一台電腦可以同時接團隊的來源和自己的來源，各走各的。
團隊的來源一定要用 `push: pr`，這樣修改都會經過審查。

管理團隊來源的人還可以在 `kit.yaml` 寫：

- `allowed_hosts`：這個來源只准連這些主機（clone、push 都檢查，每個來源各管各的）；有列 Gitea 主機，kit 才會把 token 送去開 PR。
- `author_domains`：送出的人的 git 信箱必須是這些網域。
- `kit_version`：kit 比這個舊的人會被提醒 `kit self-update`。

## 更新

打 `kit self-update`，再 `kit sync`。照第 1 節裝的（有 `kit-rs.build`），`kit self-update` 會拿公司 agentkit repo 的新版，用 cargo 從那一版的原始碼編 kit-rs（第一次幾分鐘，之後只編改到的），編好、核過它是那一版才換上；編不起來（例如沒有 cargo、編譯失敗）就說原因，kit 維持原本的版本。編的暫存放在 `~/.cache/agentkit/kit-rs-build`（Windows：`%LOCALAPPDATA%\agentkit\kit-rs-build`），可以刪，下次會重編。

`kit self-update` 也不行時（例如 kit 壞到跑不起來）：在公司 agentkit 的 clone 裡 `git pull`，再貼一次第 1 節那一段（編、放、裝），最後 `kit sync`。

每一版改了什麼、更新後要做什麼，看 [changes.md](changes.md)。更新後把終端機程式整個關掉重開。每台跑 agent 的電腦或主機（例如連到的公司 Linux）都要更新。

**公司的 kit 不會自己跟上新版**：`git pull` 拿的是公司 agentkit repo 裡的版本。kit 在外面的原始 repo 出了新版，要有人把它帶進公司的 repo，大家才更新得到。

## 跟上新版（管理公司 kit repo 的人）

多久做一次：changes.md 寫「每台都要更新」或跟資安有關的，出版後就帶進來；其他的至少每個月一次。

1. 在連得到原始 repo 的電腦上，clone 原始的 agentkit（之後 `git pull`），照第 1 節在那份 clone 編好、裝好，`kit --version` 記下版本（`export-self` 匯出的是裝 kit 的那份 clone）。
2. 輸出一份給公司用的：

       kit export-self <新的空資料夾> --version <版本>+gitea.<這版帶進來第幾次，從 1 起>

   有不該帶進公司的字或非文字檔時，它會失敗、不留下資料夾：照訊息處理後再跑。
3. 在公司 agentkit repo 的 clone 裡，**先刪掉所有追蹤的檔**（`git rm -r -q .`），再把輸出資料夾的內容整個複製進來：原始 repo 拿掉的檔才不會留在公司這邊。
4. `git add -A`，commit 訊息照 export-self 最後印的寫（`kit <版本>+gitea.<N>`），照公司的規定推上去（要審就開 PR）。
5. 團隊來源的 `kit.yaml` 的 `kit_version` 改成這一版：還沒更新的人在 `kit sync`、`kit list` 時會被提醒更新。
6. 看 changes.md 從上次帶進來的版本到這版之間，有沒有「更新後要做」的事，轉告大家。

kit 壞到跑不起來的人，一樣在自己的 clone 裡 `git pull`，再貼一次第 1 節那一段。

### 通用規則庫（library 來源，選用）

kit 原始 repo 同一個 GitHub 帳號底下有 `agentkit-library`：誰都能用的規則和 skill（回覆語言、寫測試、清 worktree 這類），沒有公司或個人的東西。公司要用的話，跟 kit 一樣先帶進 Gitea：

1. 第一次：在 Gitea 開一個空的 `agentkit-library` repo；在連得到 GitHub 的電腦上 `git clone` 原始的 library，`git remote add gitea <Gitea 的網址>`，`git push gitea HEAD:main`（照公司的規定，要審就開 PR）。
2. 團隊來源的 `kit.yaml` 加一行 `include: [<Gitea 上 library 的網址>]`：大家 `kit sync` 時 kit 會自動 clone 它，之後跟團隊來源一起同步，不用每個人自己 `kit init`。要大家都裝的規則寫在團隊來源的 `required`，library 自己的 `recommended` 只是建議。
3. 跟上新版：跟 kit 同時做（上面的頻率）。在那份 clone 裡 `git pull`，看一下 `git log` 新增了什麼，再 `git push gitea HEAD:main`。只往前推，不改歷史；公司自己要改的規則放團隊來源，不要改 library，不然下次帶新版會衝突。

只帶 library。原作者自己用的私人來源（寫著 `private: true` 的）不要帶進公司。

## 給 IT 的說明：Claude 開啟時 kit 讀 claude.exe 的記憶體

`kit sync` 會在 Claude Code 的設定（`%USERPROFILE%\.claude\settings.json`）加一個 SessionStart hook：每次 Claude 開啟時跑 `kit sync --hook`。
它做兩件事：在背景同步來源（最多每 10 分鐘一次），和檢查這個 Claude 有沒有在存對話紀錄。

檢查對話紀錄在 Windows 上是這樣做的：

1. 從 hook 的行程往上找父行程（最多 6 層），找到名字是 `claude` 的那個（`claude.exe`）。每一層的父行程是用下面的 `OpenProcess` 和 `NtQueryInformationProcess` 問的（只問父行程是誰，不讀記憶體）。
2. 用 `kernel32.dll` 的 `OpenProcess` 打開它，權限只有 `PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ`（0x1010）。
3. 用 `ntdll.dll` 的 `NtQueryInformationProcess` 找到它的 PEB，再用 `kernel32.dll` 的 `ReadProcessMemory` 讀出它的環境變數區塊（最多 4 MB），用完 `CloseHandle`。
4. 只看裡面有沒有 `CLAUDE_CODE_CHILD_SESSION=1`、`CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1`。有前者沒後者，就在 Claude 畫面上警告「這個 session 沒有在存對話紀錄」。

- 這幾個 Windows API 是 PowerShell 執行時用 `System.Reflection.Emit`（`DefinePInvokeMethod`）宣告的：不用 `Add-Type`、不編譯、不寫任何檔案、不用管理員。
- 只讀這個使用者自己開的 `claude.exe`，不寫任何行程的記憶體；讀到的環境變數不存檔、不送到網路上。
- 讀不到時（32 位元的 PowerShell、權限不夠、用 npm 裝的 Claude 行程名字是 `node`）什麼都不做，也不警告。
- 防毒或 EDR 如果有「腳本動態宣告 P/Invoke」或「讀別的行程記憶體」的規則，可能會標記 `powershell.exe` 做這件事。

**關掉這個檢查**（關掉後 kit 不打開任何行程，也不宣告這些 API；背景同步照常）：

- 只給 Claude 用：在 `%USERPROFILE%\.claude\settings.json` 的 `env` 加一行：

      "env": { "KIT_TRANSCRIPT_CHECK": "0" }

  （已經有 `env` 的話，把 `"KIT_TRANSCRIPT_CHECK": "0"` 加進去。）
- 或設成使用者的環境變數，在 PowerShell 打：

      [Environment]::SetEnvironmentVariable('KIT_TRANSCRIPT_CHECK', '0', 'User')

  設完開新的終端機（終端機程式要整個關掉重開），之後開的 Claude 才會帶到這個設定。
- `settings.json` 裡已經有叫 `transcript-check` 的 hook（自己做同一件事的）時，kit 也不做這個檢查。

Mac、Linux 不讀記憶體：Mac 用 `ps -E`，Linux 讀 `/proc/<pid>/environ`，一樣用 `KIT_TRANSCRIPT_CHECK=0` 關掉。

## 常見問題

- **「沒辦法 clone」**：先自己 git clone 一次，確定登得進 Gitea。
- **同步說「沒辦法更新…還沒送出的檔案」**：你在來源資料夾改了檔案還沒送出，先送出或還原，再同步。
- **新加的 MCP 沒出現**：把那個 agent 關掉重開。
- **MCP 有列出來但連不上**：團隊的 `mcp/*.yaml` 用的指令（例如 `npx`、`python3`）這台電腦要有。`python3` 在 Windows 常常是微軟商店的空殼，要裝真的 Python。
- **送出時說「git 的作者信箱 … 不是公司網域」**：`git config --global user.email 你的公司信箱`（`GIT_AUTHOR_EMAIL` 有設的話也要改）。
- **Claude 一開就說「這個 session 沒有在存對話紀錄」**：這個 Claude 是從別的 Claude 裡開的，關掉後 `/resume` 找不回來。先叫它寫交接檔，關掉，在新的 PowerShell 打 `$env:CLAUDE_CODE_FORCE_SESSION_PERSISTENCE='1'; claude` 重開。
- **Claude 沒讀到團隊規則**：照「更新」那段換新版（舊版在 Windows 寫的路徑 Claude 讀不到），再 `kit sync`。
