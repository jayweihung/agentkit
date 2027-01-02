# agentkit

`kit` 管理 AI 寫程式工具（Claude Code 等）的 rule、skill、MCP、工具權限，
以及把這四樣綁在一起的 agent。不用 root、不用 Python。

## 安裝

Linux / macOS（需要 bash、awk、git）：

    git clone <這個 repo 的網址> ~/src/agentkit
    sh ~/src/agentkit/unix/install.sh

macOS：同上。內建的 bash 3.2 和 awk 就夠，不用 Homebrew。
若還沒有 git，先打 `xcode-select --install`。PATH 會加進你的 shell 會讀的檔
（zsh → `~/.zshrc`，bash → `~/.bash_profile`）。

kit 本體是一個執行檔 kit-rs（原始碼在 `rs/`），`unix/kit` 只負責叫它。安裝腳本從 `~/src/kit-rs.git`（團隊的 CI 放編好的）拿同一個
commit 的；沒有的話，裝好 Rust 自己編，再放到 kit 旁邊（安裝腳本最後會印出這行）：

    cd ~/src/agentkit/rs && KIT_COMMIT=$(git rev-parse HEAD) cargo build --release && cp target/release/kit-rs ~/.local/share/agentkit/

Windows（Windows PowerShell 5.1 內建就有，不用管理員權限）：

    git clone <這個 repo 的網址> %USERPROFILE%\src\agentkit
    powershell -NoProfile -ExecutionPolicy Bypass -File %USERPROFILE%\src\agentkit\windows\install.ps1

裝到 `%LOCALAPPDATA%\Programs\agentkit`，並加進你的 PATH（開新的終端機後生效）。
在 cmd 和 PowerShell 都是打 `kit`。

各版改了什麼：[docs/changes.md](docs/changes.md)。

## 使用

    kit init <團隊來源的網址>     第一次
    kit list [--json]             有哪些、在用哪些
    kit add skill <名字>...       開始用（整個帳號：每個資料夾、每個 agent 都有；一次可以給好幾個）
    kit rm  skill <名字>          不用了
    kit add --dir <資料夾> skill <名字>   只加到這個資料夾（在這裡和子資料夾開的 agent 才有）
    kit rm  --dir <資料夾> skill <名字>
    kit run <agent> [--tool codex|omp]   開一個做好的 agent（預設 Claude）
    kit open claude [--agent <名字>] --tab <分頁>   這個分頁自己一份規則、技能、MCP、外掛、記憶（給 Herdr 這種畫面程式用）
    kit add --tab <分頁> skill <名字>  只加到這個分頁
    kit sync                      全部換成來源最新的（自動的同步不換已經在用的）
    kit sync --dry-run            先看 skill 會怎麼改（不動任何檔案），最後給一個雜湊
    kit sync --expect <雜湊>       照那份清單改；清單變了（來源更新、你又改了 skill）就什麼都不改
    kit sync --only <種類>:<名字>  只把這一個換成來源最新的（rule、skill、mcp、plugin），別的不動
    kit hold <種類> <名字> [--off]  固定在這台現在用的這一版：連 kit sync 都不換它（--off 取消）
    kit add|rm|sync … --no-tell   這次不告訴開著的 agent（見下面）
    kit self-update               更新 kit 本身
    kit status --json             這個帳號用哪一版：kit 和每個來源的 commit、核准的 commit（給程式讀）
       [--lite] [--since-hash H] [--with patrol,mine]   清單用的瘦身版、沒變就只回 {"same": true}、一次帶上 office patrol 和 mine（0.32.40 起，見「給程式讀的介面」）
       --fields tasks,channels,pending   只要這幾塊（0.32.2 起；self、approvals、pending、tasks、office、channels、sources、answered、relaunch、compact、cells；沒要的不算，kit、api、user、at 一定有）
    kit list --json [--dir 資料夾] [--pid 程式編號] --fields summary|區塊|items.欄位,…
                                  只要這幾塊（0.32.2 起）：summary 是算好的摘要（這個資料夾的 user、agent 名字、rule／skill／mcp 各用到幾個、新的幾個）；items.kind,items.name 只給每項的這幾個欄位；kit 一定有。
                                  kit list --json 有快取：來源、kit 的設定和狀態、那個資料夾（和上面幾層）給 agent 讀的檔都沒改就直接回上次的（最多一小時）
    kit uninstall [--self]        移除

kit 壞了（連 `kit self-update` 都不能跑）：重跑安裝腳本就好，`sh ~/src/agentkit/unix/install.sh --rev <commit>`（Windows：`install.ps1 -Rev <commit>`）。它把 kit 和同一個 commit 的 kit-rs（從 `~/src/kit-rs.git` 拿）一起重放；kit-rs 先核過 sha256（有核准紀錄就照簽過的那份，沒有就照 `SHA256SUMS`）和它自己說的 commit，不對就停下來、什麼都不動。`~/src/kit-rs.git` 沒有那一版的，停下來、kit 不動，並說有的是哪一版（還沒裝過 kit 的：檔案先放好，印出自己編 kit-rs 的那行）。只有一台要馬上退版也是這一行；下次 `kit self-update` 會再換回新版。

`kit self-update`（0.31.1 起）：沒有核准紀錄時，裝的是 clone 現在的分支的 upstream（例如 `github/master`，CI 測過才推上去的）那個 commit，不是 clone 的 HEAD：clone 裡還沒推上去、還沒過 CI 的 commit 不會裝上來，clone 的分支和檔案也不動（`git fetch` 之後用 `install.sh --rev <commit>`／`install.ps1 -Rev <commit>` 裝那個 commit）。印「已更新到 0.31.1（<commit>）」，再一行「裝的是 github/master 那一版；本機 clone 比它多 N 個 commit 沒裝」。分支沒有 upstream 時說一聲，裝 HEAD（跟以前一樣）。裝了哪個 commit 記在安裝資料夾的 `.rev`。

團隊的 kit.yaml 可以寫 `kit_version: 0.2.0`：kit 比這個舊的人，`kit sync` / `kit list` 會提醒一次去 `kit self-update`。

內容 repo 的 PR 自動檢查（Gitea Actions，Linux runner）：

    kit ci-template .gitea/workflows/kit-check.yaml

要在 repo 或組織設定 Actions 變數 `AGENTKIT_REPO`（agentkit repo 的 git 網址；私有的話再加 secret `AGENTKIT_TOKEN`），
並在分支保護把 `kit-check` 設成必須通過。細節看範本裡的註解。

kit 只改自己加的部分，而且只寫這台電腦有裝的工具：

| | rule | skill | MCP | 團隊禁用的工具 |
|---|---|---|---|---|
| Claude Code | `~/.claude/CLAUDE.md`（標記之間，@ 引用） | `~/.claude/skills/` | kit 自己的外掛 `kit-mcp`（0.10.0 起，見下面；Claude 太舊時 `~/.claude.json`） | `~/.claude/settings.json` 的 `permissions.deny` |
| Codex | `~/.codex/AGENTS.md`（標記之間，內容直接放進去） | `~/.agents/skills/` | `~/.codex/config.toml`（標記之間） | MCP 工具 → `disabled_tools`；shell、改檔 → `~/.codex/hooks.json` 的 `kit codex-guard`（kit 0.6.7 起） |
| omp | `~/.omp/agent/AGENTS.md`（同上） | `~/.agents/skills/` | `~/.omp/agent/mcp.json` | `~/.omp/agent/hooks/pre/kit.js`（kit 0.6.7 起） |

Codex 自己新增的設定（例如信任某個資料夾的 `[projects."…"]`）會加在 `config.toml` 最後面、落進 kit 那段裡；kit 記得自己上次寫了什麼（`~/.config/agentkit/codex-block.toml`），`kit sync` 時把不是它寫的搬到那段外面，不會洗掉。改 JSON 前會留一份 `.kit-backup`。kit 放的 skill 你改過，kit 就不蓋、也不刪：`kit sync` 跳過它並提醒；`kit rm` 或 agent 不再要它時留著，之後歸你管；`kit sync --force` 會先把你改的那份搬到 `~/.config/agentkit/backups/skills/<名字>-<時間>/` 再換上新的。想先看清楚再動手：`kit sync --dry-run`（或 `kit sync --force --dry-run`）列出每個 skill 會新增、更新、拿掉、跳過、還是先備份再換，不改任何檔案（來源的最新版抓到一份暫存的複本裡看，你這台的來源和 `machine.yaml` 不動，所以規則也不會先換；0.10.0 起），最後印一個雜湊；確定了打 `kit sync --expect <雜湊>`（有 `--force` 就兩次都加）。到時候 kit 重算一次，來源更新了或你又改了某個 skill、清單不一樣了，就什麼都不改（錯誤代碼 `plan-changed`），請你再看一次。只管 skill；rule、MCP 等照常更新。**預設不換**（0.13.0 起）：自動的同步（Claude 開啟時）、`kit add`／`kit rm`、`kit run` 順便做的那次，只裝新加的、拿掉不要的，**這台已經在用的規則、技能、MCP、外掛都不換**，來源改了也一樣；要換：`kit sync --only <種類>:<名字>` 只換那一個，自己打 `kit sync` 全部換。規則和 MCP 由 kit 先存一份在 `~/.config/agentkit/store/`，Claude 的規則也 `@` 這一份（以前直接讀來源裡的檔，來源一改就生效），一台只有一份（帳號和資料夾用同一份）；`kit rm` 再 `kit add` 一個規則或 MCP 會拿來源最新的。`kit hold <種類> <名字>` 把這一版固定住（記在 `state.tsv`），連打 `kit sync` 都不換它、`--dry-run` 寫「固定在這一版」；`--only` 照樣換（換完還是固定）；`kit hold … --off` 取消。`kit run <agent>` 例外：每次開都從來源複製一份新的。Claude 開啟時會在背景自動 `kit sync`（最多每 10 分鐘一次）。Codex、omp 也一樣（kit 0.6.7 起）：Codex 是 `~/.codex/hooks.json` 裡同樣的 hook（Codex 第一次看到新的 hook 要你信任：在 Codex 打 `/hooks`；kit 寫進新的或改過的 hook 時先問 Codex，Codex 已經信任就不提，還沒信任才用 `kit pending` 提醒你，你信任之後下一次 `kit sync` 收掉提醒；`~/.config/agentkit/codex-own-hooks` 第一行寫 `trust` 的帳號，kit 自己信任它寫的這三個：每一欄都跟它寫的一樣、kit 是正式裝的那份、別的帳號改不了才算，root 不做，別人的 hook 和你停用的不碰），omp 是 `~/.omp/agent/hooks/pre/kit.js`（kit 寫的檔，第一行有標記；同名的檔是你自己的就不動）。context 快滿時提醒寫 HANDOFF.md 的 hook（`kit handoff-hook`）Codex 也有，數字從它的對話檔讀；omp 還沒有。

**改了之後告訴開著的 agent**（0.14.0 起）：`kit add`、`kit rm`、`kit sync`（自己打的和 Claude 開啟時自動的）改到開著的 agent 用的東西時，kit 自己告訴這台每個開著的 agent（Herdr 的 `hc ls` 列出的；用別的帳號跑的、例如 `sudo -i` 的 root 不算）。哪個工具要做什麼跟 Herdr 的 Kit 面板同一張表：Claude 的外掛、kit-mcp 的 MCP，omp 的技能、外掛、MCP 打 `/reload-plugins`；拿掉的東西、`kit add` 加的規則用一句話告訴它（「kit 剛從整個帳號拿掉技能 x：之後不要再用它」「kit 剛把規則 x 加到整個帳號（這個對話開始時還沒有）：請先讀 …，之後照它做」）；只在對話開始時讀的（Claude 的規則、`~/.claude.json` 的 MCP，Codex 的 MCP、外掛，omp 的規則、有 hook 的外掛）kit 不幫你關，記一筆 `kit pending`（`relaunch`：「要你同意：重開 N 個 agent（…）才讀得到新的…」）等你點頭。`--dir` 的只告訴在那個資料夾（含子資料夾）開的。用 `hc send --queue --key reload` 送：agent 在忙時 Herdr 先留著，它停下來才打進去，同一件事只留一份；這台的 hc 還不認得 `--queue`（舊的 Herdr core）就只送給閒著的（`--if idle`），在忙的寫在輸出裡，要的話自己打。沒有 `hc` 就不送。`--no-tell` 這次不說（例如畫面程式自己送的時候）；`--json` 印出告訴了誰（見「給程式讀的介面」）。

**Claude 沒在存對話紀錄時提醒你**：在另一個 Claude 的終端機裡開的 Claude（例如 Claude 幫你開新視窗）會帶著 `CLAUDE_CODE_CHILD_SESSION=1`，
這樣它不寫對話紀錄，關掉後 `/resume` 找不回來。kit 的 SessionStart hook（就是上面那個自動同步）每次 Claude 開啟時會看
Claude 本身啟動時的環境（不是 hook 自己的，Claude 給每個 hook 都設了這個變數），是這種情況就在畫面上警告，也告訴 Claude 要先寫交接檔。
用 `CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1 claude` 開就會存（Mac／Linux：`env -u CLAUDE_CODE_CHILD_SESSION CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1 claude`）。

- Mac 用 `ps -E`、Linux 用 `/proc/<pid>/environ`。Windows 讀 `claude.exe` 的 PEB（不用編譯、不用管理員；要 64 位元的 PowerShell）；
  用 npm 裝的 Claude（行程名字是 `node`）找不到，就不檢查。讀不到一律不警告。
- 你自己已經有做同一件事的 hook（`~/.claude/settings.json` 裡有 `transcript-check` 這個字）時，kit 不再說一次。
  不要 kit 檢查：在 settings.json 的 `env` 加 `"KIT_TRANSCRIPT_CHECK": "0"`。
- Codex、omp 沒有這種情況：從別的 agent 裡開也照樣存（`~/.codex/sessions/`、`~/.omp/agent/sessions/`），
  只有你自己下 `codex exec --ephemeral`、`omp --no-session` 才不存，所以 kit 不替它們檢查。

`kit run <agent>` 只在這次啟動時帶入 agent 的東西，不改設定檔：

| | rule + 提示 | skill | MCP | 外掛（`plugins:`，0.19.0 起） | tools.only | tools.deny |
|---|---|---|---|---|---|---|
| Claude | ✅ | ✅ | ✅ | ✅（`--plugin-dir`） | ✅ | ✅ |
| Codex | ✅ | ✅（列在提示裡，用到時才讀） | ✅ | ✗（Codex 只能整個帳號裝外掛：`kit add plugin`） | ✗ | 只限 MCP 工具 |
| omp | ✅ | ✅ | ✅（一個暫時的 plugin 資料夾，`--plugin-dir`；工具名字前面多 `kit:`） | ✅（`--plugin-dir`） | ✅（換成 omp 的工具名字） | ✅（一個暫時的 omp 擴充，`--extension`） |

agent 檔的開頭可以寫 `rules:`、`skills:`、`mcp:`、`plugins:`（0.19.0 起）、`tools:`，每一項都要是來源裡有的（`kit check` 會查）。

Claude 的 `tools.only` 可以寫限一個網域的 `WebFetch(domain:game8.co)`（網域只能有英數字、`.`、`-`，一條一個網域）：kit 給 Claude 的 `--tools` 只放 `WebFetch`，`--allowedTools` 放整條。
別的括號寫法（`Bash(git status:*)`、`Bash(*)`、`WebFetch(domain:*)`、一條寫兩個網域）`kit check` 會報、`kit run`／`kit open` 不開：前綴規則有已知的繞法。
清單全是 MCP 工具（`mcp__…`）或 `WebFetch(domain:網域)` 時，kit 再加 `--permission-mode dontAsk`，範圍外的（別的網域、沒列的 MCP 工具）直接被拒；
清單裡有沒括號的內建工具（`Read`）就不加，那些照常問。
這時清單裡有列工具的 MCP 伺服器，沒列的工具由 kit 的 hook（`kit mcp-only-hook`）擋，伺服器之後加的也一樣，不用寫進 `tools.deny`；清單裡一個工具都沒列的伺服器，照舊除了 `tools.deny` 都能用。只有 Claude 有這道：Codex 照 `tools.deny`。
`tools.allow`（只有 Claude）列這個角色不用問就能用的 MCP 工具，kit 轉成一條一條的 `--allowedTools`；只收確切的 `mcp__伺服器__工具`（英數字、`_`、`-`），伺服器要在角色的 `mcp:` 裡，內建工具、萬用字元、括號寫法、`tools.deny` 也有的都拒絕（`kit check` 報、`kit run`／`kit open` 不開）。名字還要在角色所在來源的 `security/tools-allow.txt`（一行一個）裡，而且是簽過的核准紀錄指的那個 commit 裡的那份（`git show`，不看工作樹）。核准紀錄看 `machine.yaml` 的 `approvals:`；沒有就看 `self_update_approvals:`（只核 kit 本身的機器，來源照舊跟 git 走，名單一樣照簽過的讀）；都沒有才看這台 `kit approve` 記下的：來源沒簽過、沒有這個檔、名字不在裡面，都不開。在名單加名字要資安給過那個 commit，來源的 git 伺服器收 push 時會擋。
有 MCP 伺服器、也有 WebFetch 的格，叫 `web_page` 之前要先對同一個網址試過 WebFetch（`kit web-first-hook`）：`web_page` 每天的頁數是全部的格共用的。PDF、接著讀下一段、讀不到對話紀錄的照放行；同一頁再叫一次也放行。

`tools.seen_urls`（`kit run`／`kit open` 開的 Claude 格；用 `kit tab use` 換成 GPT 的，由 `kit mcp-gate` 照 Codex 自己記的搜尋結果核對）列「交出去的網址要是自己搜尋到的」的 MCP 工具：叫它之前，`kit mcp-only-hook` 讀這段對話的紀錄，參數裡每個網址（有 `//` 的字）都要跟某次 `WebSearch` 結果的網址一字不差，差一個字、沒搜尋過、讀不到紀錄、8 秒讀不完都擋，並告訴那格是哪個網址。
模型自己寫的、搜尋的摘要文字裡的、別的工具回的都不算。參數裡有網址時，那個參數要是一段正確的 JSON（或整個就是一個網址），網址自己一欄。只收確切的 `mcp__伺服器__工具`，伺服器要在角色的 `mcp:` 裡、工具要在 `tools.only` 裡，`tools.only` 也要有 `WebSearch`；不合的 `kit check` 會報、`kit run`／`kit open` 不開，用 Codex、omp 開也不開。它只管網址：沒有 `//` 的（`example.org/x`）和寫在別的字裡的內容不看，收的那邊照樣只收 `https://`。角色有 `Bash` 或寫檔的工具時不算數：它改得到對話紀錄。
網域限制只有 Claude 做得到：omp 沒有對應的工具，`WebFetch(domain:…)` 在 omp 裡就是不能抓網頁；Codex 的 tools.only 管不到它自己的上網工具（kit 會說）。要靠網域限制的 agent 用 Claude 開。

### 每個分頁自己一份：`kit open --tab`（0.17.0 起）

    kit open claude --tab t12                     這個分頁的 Claude，用分頁 t12 那一份
    kit open claude --agent hello --tab t12       新的分頁一開始放 hello 的規則、技能、MCP、提示、工具限制
    kit open --agent hello --tab t12              同上，開 hello 上次用 kit tab use 選的那一家和型號（沒選過：Claude）
    kit open codex --tab-env HC_TERMINAL_ID -- resume <id>   分頁名稱從這個環境變數拿；-- 後面是工具自己的參數（有角色的分頁在辦公室的機器上，GPT 開在沙箱裡、不收這些參數：接著做用 kit tab use）
    kit add --tab t12 skill zh-docs               只有這個分頁有（kit rm --tab 拿掉）
    kit tab show t12 [--json]                     這個分頁、它的資料夾、整個帳號各有什麼
    kit tab pics t12 [--json]                     它那段對話裡最近 40 張圖；加上 id 就印那張原圖（base64）
    kit tab bind <agent> [--tab t12]              這一格從現在起是這個 agent：進度、要你同意的事、Claude 的記憶跟著 agent
    kit tab resume t12 [--json]                   t12 的 Claude 結束了、只剩 shell：在那一格打字接回它上次的對話
    kit tab use t12 codex [--model M] [--check]   t12 改由 GPT 接著做，會留著（claude：換回來）；額度用完自己換見 docs/changes.md（#1362）
    kit tab use root/t13 codex|claude [--model M]   在放主機管理那一格的機器上：記下選的，由 root 自己等它閒下來才換，GPT 最久 24 小時
    kit tab rm t12                                分頁關掉了：清掉它那一份；kit tab keep t1 t3：留這些和還在跑的，別的清掉

同一個資料夾開好幾個分頁，每個分頁還是各自一份。給 Herdr 這種一個分頁一個終端機的畫面程式用：它每開一個分頁就用
`kit open` 開，把分頁的名字交給 kit（kit 只把它當名字，不認識畫面程式），分頁關掉時叫 `kit tab rm`。

- 一個分頁讀到三層：分頁自己的（`~/.config/agentkit/tabs/<分頁>/`，kit 用參數帶進去）、資料夾的（`kit add --dir`）、整個帳號的（`kit add`）。
  下面兩層工具本來就讀；分頁裡的哪一項下面已經有，開的時候就不帶（技能先放在分頁的 `hidden/`，下面拿掉了再拿回來），
  `kit add --tab` 也不讓你加（錯誤代碼 `below`）。
- `--agent`：agent 檔複製一份到分頁（`agent.md`），它的規則、技能、MCP、外掛（0.19.0 起）各複製一份。之後改 agent 檔，
  已經開過的分頁**下次開（重開）時**照新的再抄一次：agent 拿掉的從分頁拿掉、加的放進來（#385：同一個角色只有一份，每一格都拿到）；
  在分頁加的（`kit add --tab`）留著，在分頁加的、拿掉的也不會改到 agent。分頁名稱已經有了就照它原本的 agent，`--agent` 不看。
- 在分頁加的（`kit add --tab`）是加的那時候這台的那一版，`kit sync` 不換；要新的就 `kit rm --tab` 再 `kit add --tab`。
- Claude 的記憶也放在分頁裡（`--settings` 的 `autoMemoryDirectory`），分頁清掉就沒了。Codex、omp 的記憶照它們自己的設定。
- 同一個分頁再開一次（例如關掉 Claude 再 `kit open claude --tab t12 -- --resume <id>` 接回對話）拿回同一份。
- 接回的 Claude 對話是別的帳號的（#436）：`kit open claude`（有沒有 `--tab` 都一樣）帶 `-c`／`--continue`／`-r <id>`／`--resume <id>` 時，看那段對話最後一行 `session-owner` 的帳號；跟現在登入的（`~/.claude.json` 的 `oauthAccount.accountUuid`）不一樣，就拿掉這幾個參數開新對話，印一行說舊的在哪，不會停在「This session belongs to another account」等人按。
- 開著時加了東西：Claude 的技能下一句就讀得到，其他（規則、MCP、外掛；Codex、omp 的技能）要重開那個 agent。
- macOS、Linux：kit 最後把自己換成工具（exec），畫面程式看到的就是工具本身。Windows 沒有 exec，kit 開工具、等它結束。
- 沒給分頁名稱（或 `--tab-env` 的變數是空的）：跟 `kit run` 一樣用一個暫時的資料夾，工具結束就刪。在 Herdr 的格子裡（有 `HC_TERMINAL_ID`）帶了 `--agent`（或 `kit run <agent>`）時，kit 把這一格記成那個 agent 的（`tab.tsv` 的 `temp 1`，之後 `--tab` 開時重做成完整的分頁），巡邏才認得它是那個 agent 的新格（#437）；那一格已經記成別的 agent 的就不動；試跑（`KIT_DRY_RUN`）也會記。
- 在 Herdr 的背景格開（`hc run --bg`，沒有分頁、不是子 agent）：kit 把這一格放進這台 agent 最多的那個工作區（加 `herdr.space` 標籤，Herdr 自己收進去），站長在左欄看得到；這台沒有放進工作區的格時，印一行說怎麼放（#385）。
- 在家目錄或根目錄（含 Windows 磁碟根目錄）開新分頁（`kit open claude --tab <分頁>`）：kit 改在 `~/agents/<分頁>` 開，自己建的這個資料夾（權限 0700、是你的、不是捷徑）在 `~/.claude.json` 設成 Claude 信任的，背景開的格不會停在「要不要信任這個資料夾」；`kit tab rm` 把這個信任改回原來的樣子（資料夾留著，同名再開會再信任）。
  從根目錄啟動時，只有接回原本就記在同一根目錄的舊分頁對話才留在原處。kit 不替根目錄設定信任。
  Windows 沒有權限位元和擁有者可以比，只看是不是 kit 建的、不是捷徑。

| | 規則 + 提示 | 技能 | MCP | 外掛 | 記憶 | tools.only / deny |
|---|---|---|---|---|---|---|
| Claude | ✅ | ✅ | ✅ | ✅（`--plugin-dir`） | ✅ | ✅ |
| Codex | ✅ | ✅（列在提示裡，用到時才讀） | ✅ | ✗（Codex 只能整個帳號裝） | 照 Codex 的設定 | 跟 `kit run` 一樣 |
| omp | ✅ | ✅ | ✅ | ✅（`--plugin-dir`） | 照 omp 的設定 | ✅ |

### `kit place`（0.18.0 拿掉了）

要開某個 agent：`kit open <工具> --agent <名字>`（Herdr 的 Agents 面板拖 hello 就是這樣開）。以前 `kit place` 放過的資料夾，
下一次 `kit sync`（或對它 `kit add|rm --dir`）時變成普通資料夾：它那時有的規則、skill、MCP（agent 的，扣掉你拿掉的，加上你加的）
都留著，寫進 `.agentkit` 變成這個資料夾自己的；agent 的提示和工具限制拿掉。kit 說一次是哪個資料夾。

資料夾的 MCP（`kit add --dir`）kit 寫進資料夾 `.claude/settings.local.json` 的 `enabledMcpjsonServers`，
並在 `~/.claude.json` 把這個資料夾設成 Claude 信任的（`projects["<資料夾>"].hasTrustDialogAccepted`），開 Claude 就直接用，不會問。
（Claude 只有在信任「這個資料夾本身」時才讀 `settings.local.json` 的這個設定；只信任上層資料夾〔例如家目錄〕、資料夾又不是 git 的話，每次開都會問「New MCP server found」。）
只動 kit 放的 MCP，信任也只給這個資料夾；資料夾裡沒有 kit 放的 MCP 了，kit 把信任改回原來的樣子。
Codex 一樣：kit 在 `~/.codex/config.toml` 信任這個資料夾（`[projects."<資料夾>"]`），Codex 才讀資料夾的 `.codex/config.toml`，開的時候不會問。kit 放的 MCP（整個帳號的、資料夾的、`kit run` 的）在 Codex 都加 `default_tools_approval_mode = "approve"`，叫它的工具不會每次問；團隊擋掉的工具照舊在 `disabled_tools`。omp 不用設定：它本來就讀 `.mcp.json`、不會問。
有人在 Claude 的 `/mcp` 把它關掉（記在 `disabledMcpjsonServers`，關掉的優先），下一次 `kit sync` 把它從那裡拿掉、重新打開，並說一聲（只動 kit 放的 MCP）。
（上面這段是 Claude 太舊、kit 照舊寫的做法；0.10.0 起見下面「Claude 的 MCP 改了不用重開」。）

**Claude 的 MCP 改了不用重開**（kit 0.10.0 起，Claude Code 2.1.330 以上；Windows 之後再做）：kit 把給 Claude 的 MCP 放在 kit 外掛清單裡的一個外掛：整個帳號的叫 `kit-mcp`（`--scope user`），一個資料夾的叫 `kit-mcp-<編號>`（在那個資料夾 `--scope local`）。`kit add|rm mcp`、`kit sync` 改它的 `.mcp.json`，**開著的 Claude 打 `/reload-plugins` 就連上新的、斷掉拿掉的**，不用重開。
- 工具名字變成 `mcp__plugin_<外掛>_<server>__<工具>`（例如 `mcp__plugin_kit-mcp_gerrit__submit_change`）。kit 寫的 deny（團隊的 `tools.deny`、agent 的）兩種名字都寫。你自己在 settings 寫的 allow 是舊名字，會再問一次。`kit used` 兩種名字都算那個 server。
- 搬家：第一次 `kit sync`，kit 先裝好 `kit-mcp`，**裝好了才**把 kit 以前寫進 `~/.claude.json` 的拿掉（只拿 kit 記得是自己的，你自己寫的一個都不動；你已經有同名的，kit 不放進外掛）。那時開著的 Claude 舊的還連著，重開一次最乾淨。
- 資料夾的：`.mcp.json` 照舊寫（給 omp），Claude 那份 kit 寫進 `.claude/settings.local.json` 的 `disabledMcpjsonServers`（不問、不開），Claude 用外掛的那份；資料夾一樣設成信任的。
- `${變數}` 照舊原樣放（值是 Claude 開的時候的環境：新設的變數要從有它的 shell 重開 Claude）。外掛資料夾只有你讀得到（700）。
- `kit uninstall` 先移掉這些外掛。沒裝 Claude、Claude 比 2.1.330 舊（kit 說一次），或裝外掛失敗：照舊寫 `~/.claude.json`／`enabledMcpjsonServers`，改了要重開 Claude。

omp 的工具限制：kit 把 Claude 的工具名字換成 omp 做同樣事的工具（例如 Read → read，Bash → bash 和 eval，Grep → grep 和 ast_grep），
omp 要用被擋的工具時會被拒絕並說原因。tools.deny 的 `Bash(git push:*)` 這種寫法 omp 也照樣擋；別的工具的 `( )` 寫法（例如 `Read(./secret/**)`）omp 擋不到，kit 會說。
團隊規定一定要擋的（required 的 deny）也寫進 `~/.omp/agent/hooks/pre/kit.js`，每個 omp 都擋。

Codex 的工具限制（kit 0.6.7 起）：Codex 要跑 shell 指令、要改檔案前，會先問 `~/.codex/hooks.json` 裡 kit 的 hook（`kit codex-guard`，在 Codex 打 `/hooks` 信任一次）。
kit 照 Claude 的寫法看：團隊規定一定要擋的、`kit run --tool codex` 那個 agent 的。
`Bash(git push:*)` 這種逐段比：指令在 `&&`、`||`、`;`、`|`、`&`、括號、反引號、換行切開，每一段從頭比（`cd x && git push` 也擋）。
Codex 改檔案是一個 patch：新增檔案算 `Write`，改、刪、搬檔案算 `Edit`。Codex 讀檔、找檔也是用 shell，所以 tools.only 沒有 `Bash` 的 agent 在 Codex 裡連檔案都不能讀；
Codex 其他的內建工具（例如搜尋網路、開子 agent）擋不到，`Read(./secret/**)` 這種別的工具的 `( )` 寫法也擋不到，kit 會說。MCP 的工具照樣寫進 `disabled_tools`。

## skill 需要的程式（node、python…）

有的 skill 要靠別的程式才能跑，例如 archify 要 Node.js 18 以上。kit 會自己看出來，缺了就幫你裝（你按了才裝）。

    kit tools                          kit 會裝哪些程式、這台有沒有、會用什麼指令裝
    kit install-tool node [--min 18]   裝 Node.js（太舊就升級）

- **怎麼看出來的**：`SKILL.md` 裡叫 agent 跑的指令（`node x.mjs`、`npx …`、`python3 x.py`、`pip install …`），`requirements.txt`／`pyproject.toml`，`package.json` 的 `engines.node`（最低版本）。也可以自己寫：`SKILL.md` 的 `requires: [node>=18]`，或來源 `kit.yaml` 的 `requires: {archify: [node>=18]}`（收來的 skill 不用改原作者的檔案）。
- **怎麼裝**：每個程式一個 `tools/<名字>.yaml`。kit 內建 node、python、git，**來源倉不能蓋過這三個**（同名的檔案不算數）；來源倉放別的名字，就多支援一個程式。

      name: node
      title: Node.js
      bin: [node]                     # 用來看版本的程式名
      install:
        mac: [brew node]
        windows: [winget OpenJS.NodeJS.LTS, scoop nodejs-lts]
        linux: [apt nodejs, brew node]   # apt 只有 root 用得到；沒有能用的就請你自己裝

  每個系統列「套件管理器 套件名」，kit 依序試這台能用的，一種裝失敗就換下一種。**只能寫這兩個字**：管理器只認 brew、apt、winget、scoop、pip，實際執行的指令是 kit 自己組的（例如 `brew install node`、太舊時 `brew upgrade node`），檔案裡寫別的指令會被略過。
  - 套件名只能是單純的名字：英文字母或數字開頭，不能有 `/`（所以不能是 brew 的 `使用者/tap/套件`、路徑或網址）；scoop 可以寫 `main/`、`extras/`、`versions/` 開頭。
  - pip 一律是 `python3 -m pip install --user --only-binary=:all: <套件>`：只裝現成的 wheel，套件的 `setup.py` 不會被執行。
  - winget 先用 `--scope user`（只裝給這個帳號）；那個套件沒有這種安裝程式時，kit 會說一聲再改成一般安裝。
- **怎麼看這台有沒有**：只看有配方的程式（沒有 `tools/<名字>.yaml` 的名字不會被執行），跑它的 `--version`，最多讀 4 KB、最多等 5 秒（`KIT_PROBE_WAIT` 可改）。Mac 沒裝 Command Line Tools 時，`/usr/bin/git`、`/usr/bin/python3` 只會跳出安裝視窗，kit 當作沒有。
- **在哪裡看到**：`kit tools`，和 `kit list --json` 裡每個 skill 的 `needs`（畫面程式可以拿來在 skill 下面顯示「⚠ 需要 Node.js 18 以上（這台沒有）［安裝］」，按了再跑 `kit install-tool`）。
- 從網路收來的 skill 不會帶 `tools/` 進來：只有你自己倉裡、或團隊審過的 `tools/` 會用到。

### skill 自己的套件（npm install、pip install）

少數 skill 帶自己的程式，要先裝套件才能跑：`package.json` 有 `dependencies`（npm），或有 `requirements.txt`（Python）。kit 也會看出來，你按了才裝：

    kit install-deps <skill> [npm|pip]   裝這個 skill 的套件（不寫就兩種都裝）

    來源裡的 skill（不動）              kit 自己的資料夾
    skills/foo/package.json  ──複製──▶  ~/.config/agentkit/deps/foo/
    skills/foo/package-lock.json        ├─ npm ci --ignore-scripts --omit=dev
                                        └─ node_modules/
                                              ▲
    ~/.claude/skills/foo/node_modules ────────┘ 連過去（Windows 是複製一份，0.18.0 起）
    ~/.agents/skills/foo/node_modules ────────┘
    ~/ai/.claude/skills/foo/node_modules ─────┘

- 有 `package-lock.json` 用 `npm ci`（照鎖好的版本），沒有才用 `npm install`。
- 一律加 `--ignore-scripts`：套件不能在安裝時跑它自己的程式。`--omit=dev`：只裝執行時要的，不裝開發用的套件。skill 帶的 `.npmrc` 不會用（不讓它換下載來源）。
- **只裝 npm registry 上的版本**：`package.json` 的 `dependencies`、`optionalDependencies`、`peerDependencies`、`overrides` 只能寫版本、版本範圍或標籤（像 `1.3.0`、`^2.0.0`、`latest`，或 `npm:別的名字@版本`）。寫 git、`github:`、`使用者/repo`、網址、`file:`、`link:`、`workspace:` 或路徑的，kit 整個不裝（npm 抓 git 套件時會跑它的程式，`--ignore-scripts` 也擋不住），清單上會寫是哪一個。
- 有 `package-lock.json` 時，每個套件都要是 registry 上的 `.tgz`（`https://registry.npmjs.org/`，或你自己 `~/.npmrc` 設的 `registry=`，要是 https）而且有 `integrity`，不能是連結。沒有 lock 時只看得到 `package.json` 直接列的套件：再往下的套件由 npm 從 registry 抓。
- 裝在 kit 自己的資料夾，不寫進來源（不會被 commit 或推上去）。每個放了這個 skill 的地方（帳號、資料夾、`kit run` 的 agent）都連到同一份。
- skill 更新後 `package.json`／`package-lock.json` 變了，就要再按一次「更新」；舊的套件不會連到新版上。
- 一次只有一個 kit 在裝（跟 `kit sync` 用同一把鎖）。先裝在旁邊一個新的資料夾，裝好才換上去：npm 失敗或你按 Ctrl-C，那個資料夾會刪掉，原本的不受影響。
- `kit uninstall` 會一起刪掉。要先有 Node.js：沒有的話先裝上面那一行的 Node.js。

Python 的做法一樣，只是裝在每個 skill 自己的 venv（`~/.config/agentkit/pydeps/<skill>/venv`），skill 的資料夾裡連一個 `.venv` 過去：

- 指令：`python3 -m venv venv`，再用那個 venv 的 python 跑 `-m pip install --only-binary=:all: --no-input -r requirements.txt`。
- `--only-binary=:all:`：只裝現成的 wheel，不從原始碼編譯，所以套件的 `setup.py` 不會被執行。沒有 wheel 的套件會裝失敗，要自己處理。
- `requirements.txt` 只能寫套件名、版本和條件（像 `requests==2.32.0`、`rich[jupyter]>=13 ; python_version >= "3.9"`）。條件（`;` 後面）只能有條件會用到的字：英數字、`_ . < > = ! ~ ( )`、引號和空白。有 `-r`、`-e`、`--index-url`、網址這類寫法，或任何地方有 ` -` 開頭的選項（條件後面也算），kit 整個不裝，清單上會寫第幾行有問題。
- 重裝時舊的 venv 先留著，裝好才刪；pip 失敗或你按 Ctrl-C，舊的會放回去。
- 有 venv 之後，kit 在帳號的 CLAUDE.md／AGENTS.md（Claude、Codex、omp）的 kit 區塊多寫一行，請 agent 用 skill 資料夾裡的 `.venv/bin/python`（Windows：`.venv\Scripts\python.exe`）執行那個 skill 的程式，不要自己再 pip install。只有帳號加了、kit 也幫它裝好 venv 的 skill 才會寫；資料夾自己的（`--dir`）CLAUDE.md／AGENTS.md 不寫這行，所以 `kit rm --dir`、`kit uninstall` 之後資料夾和原本一模一樣。`kit run` 的 agent 有這種 skill 時，提示裡也有這行。
- Debian/Ubuntu 沒有 venv 時，要先裝 `python3-venv`（kit 會說）。

## MCP

一個 MCP 是來源裡的一個 `mcp/<名字>.yaml`。兩種寫法：

    # 在這台電腦跑一個程式                  # 連到一個網址
    command: npx                            type: http          # 或 sse
    args:                                   url: https://mcp.example.com/mcp
      - -y                                  headers:
      - "@scope/server@1.2.3"                 Authorization: "Bearer ${MCP_TOKEN}"
    env:
      API_TOKEN: ${API_TOKEN}

只想開 MCP 的其中幾支、名單由那支程式自己認時，用 `env` 裡名字以 `_MCP_ONLY` 結尾的一欄列（逗號分開）。用它的角色有寫 `tools.only` 的，同樣幾支也要列進去（故意不給的列在 `tools.deny`），漏了 `kit check` 會說。

**密碼、token 不放在來源裡**：寫成 `${變數名}`，值放在每台電腦自己的環境變數。`kit check`（所以 `kit push` 也是）看到像密碼或 token 的值直接寫在 mcp 的 yaml 裡就不讓過（只說是哪一欄，不印出值）。
`${變數名:-預設}` 的預設也算：預設像密碼或 token 也不讓過（貼上時換成 `${變數名}`）。

kit 看錯了（其實不是密碼，例如很長的 ID）：在那個 yaml 最上層寫 `not_secret`，列出是哪一欄（寫法跟 `kit check` 說的一樣），`kit check` 就不管那幾欄：

    command: npx
    args: [-y, "@acme/server@1.2.3", --workspace=Ab3dEf5GhIj7KlMn9PqRs1Tu]
    not_secret: ["args[3]"]          # env.名字、headers.名字、url、args[第幾個，從 1 算]
`kit sync` 時這台電腦沒設的變數會提醒一次（說名字）。
`command`、`args` 裡的 `${HOME}`，kit 寫進各工具的設定時直接換成這台電腦的家目錄（Windows 是使用者資料夾，`${USERPROFILE}` 也一樣換）：omp、Codex 不會自己代換。其他的 `${變數}` 照原樣放。

### 貼上設定

別人給的 MCP 設定（README 上的 JSON、`claude mcp add …` 那一行）不用自己改寫：存成檔案，kit 幫你轉成上面的 yaml。

    kit new mcp [名字] --config <檔案> [--to 來源]     （檔案寫 - 就從標準輸入讀；Windows 寫 --config 後面不接檔案，Windows PowerShell 傳不了單獨的 -）
    kit new mcp [名字] --config <檔案> --look          只看會寫成什麼，不寫（JSON，見「給程式讀的介面」）

看得懂的寫法：

- JSON：`{"mcpServers": {"名字": {...}}}`、`{"名字": {...}}`，或只有一個 server 的 `{...}`（`command`、`args`、`env`、`type`、`url`、`headers`）。
- `claude mcp add …`（`--transport stdio|http|sse`、`-e K=V`、`-H "K: V"`；`-s` 不管）、`codex mcp add 名字 [--env K=V] -- 程式 參數…`（`--url`、`--bearer-token-env-var` 也可以）。
- Codex 的 `config.toml`（`[mcp_servers.名字]` 那幾段）。

不寫名字時用設定裡的名字（改成小寫英文、數字和 `-`）。設定裡有好幾個 server 時，kit 列出它們的名字，請你寫要哪一個。

例一：跑一個程式（`gh.json`）

    {"mcpServers": {"github": {"command": "npx", "args": ["-y", "@modelcontextprotocol/server-github"],
                               "env": {"GITHUB_PERSONAL_ACCESS_TOKEN": "（你的 token）"}}}}

    $ kit new mcp --config gh.json
    已建立 mcp/github.yaml（在 team）
      env.GITHUB_PERSONAL_ACCESS_TOKEN 像是密碼或 token：檔案裡寫成 ${GITHUB_PERSONAL_ACCESS_TOKEN}（值沒有寫進去）
      每台電腦要先設定環境變數：GITHUB_PERSONAL_ACCESS_TOKEN
      套件 @modelcontextprotocol/server-github 固定在 2025.4.8 版。先裝好（不然每次啟動時下載）：kit install-deps mcp github

例二：連到一個網址（`notion.txt`）

    claude mcp add --transport http notion https://mcp.example.com/mcp -H "Authorization: Bearer xxxxxxxx"

    $ kit new mcp --config notion.txt
    已建立 mcp/notion.yaml（在 team）
      headers.Authorization 像是密碼或 token：檔案裡寫成 ${NOTION_TOKEN}（值沒有寫進去）

寫好後跟自己寫的一樣：`kit add mcp <名字>` 開始用，`kit push` 送出去。檔案裡的 token 換掉了，但貼上的原始檔案還在：用完記得刪掉。

**哪些算密碼或 token**（換成 `${…}`，報告只說變數名字，不印出值）：

- 名字裡有 `KEY`、`TOKEN`、`SECRET`、`PASSWORD`、`PASSWD`、`PASSPHRASE`、`AUTH`、`CREDENTIAL`、`COOKIE`、`SESSION`，或有一段（`_`、`-` 隔開或大寫開頭的一段）就是 `PAT`、`PASS`、`PWD`、`PW` 的 env、header、網址參數、`--參數=`（例如 `DB_PASS`、`MYSQL_PWD`；值是空的、`${…}`、true/false、數字、路徑的不算）。
- `${變數名:-預設}` 的預設：變數名字像上面那樣，或預設本身像 token（換成 `${變數名}`）。
- `Authorization`、`Cookie` header（`Bearer ` 這種開頭留著）。
- 看起來就是 token 的值：`sk-`、`ghp_`、`github_pat_`、`xox…-`、`AKIA`、`glpat-` 這類開頭，或很長的亂碼（20 個字以上、大小寫加數字而且混得很亂，或 32 個以上的十六進位）。
  英文字接起來的（像 `AcmeCorpProduction2024`）不算亂碼。
- 網址裡的密碼（`https://user:密碼@…`）、像 token 的路徑段。

變數名字：env 就用原本的名字；其他的是「server 名字＋欄位」，例如 `NOTION_TOKEN`、`WEB_API_KEY`（server 名字是數字開頭的，前面加 `MCP_`，例如 `MCP_1PASSWORD_TOKEN`）。

**每個工具怎麼用**：

| | 跑程式的 MCP | 網址的 MCP（http） | sse | `${變數}` |
|---|---|---|---|---|
| Claude Code | `command`、`args`、`env` | `type`、`url`、`headers` | ✅ | Claude 自己代換 |
| omp | 同上 | 同上 | ✅ | omp 自己代換（`command`、`args` 裡的不換：`${HOME}` kit 先換好） |
| Codex | `command`、`args`、`env` | `url`、`http_headers` | ✗（不放進 Codex，說一次） | 只有整個值：env 同名 → `env_vars`（直接傳過去）；`Authorization: Bearer ${X}` → `bearer_token_env_var`；header `${X}` → `env_http_headers`。其他地方的 `${…}` Codex 不會代換：照字面放進去並說一次（header 這樣的就不放）；網址裡有 `${…}` 的整個不放 |

### MCP 的套件（npx、uvx）

`npx 套件`、`uvx 套件` 每次啟動都可能下載最新版。所以：

- **貼上時固定版本**：沒寫版本的，kit 查現在最新的版本寫進去（npm：`npm view`；Python：PyPI 的 JSON，`KIT_PYPI_URL` 可以換）。這是 `kit new mcp --config` 唯一會連網的地方；查不到就不固定，提醒你。
  npm 寫了範圍或標籤的（`套件@^1`、`套件@next`）：固定在符合它的最新版本（`npm view "套件@^1" version`），並提醒你原本寫什麼、固定在哪一版；寫了確切版本的（`套件@1.2.3`）照寫的。
- 它要的程式（`npx`→node、`uvx`→uv、`python`→python、`docker`→docker）列在 `kit list` 的 `needs`，跟 skill 一樣（node、python、git 以外的要有 `tools/<名字>.yaml`）。
- **你按了才裝**：`kit install-deps mcp <名字>` 把那個版本裝在 kit 自己的資料夾 `~/.config/agentkit/mcp-deps/<名字>/`（npm：`--ignore-scripts`，只能是 registry 上的套件；Python：自己的 venv、只裝 wheel，規則跟 skill 的套件一樣）。裝好後 `kit sync` 把每個工具的設定改成直接跑裝好的那份（npm：`node <套件的 bin>`；Python：venv 裡的程式），不再每次下載。
- 沒裝的照樣用 `npx`／`uvx`，`kit list` 會寫「每次啟動時下載」。`uvx --index-url …` 這種 kit 認不得的寫法不幫它裝。改了版本要再裝一次。

## agent 的 context 用了多少

    kit context --pid <agent 的 pid> [--tool claude|codex|omp] [--dir 資料夾]

印出 JSON：`used`（用了幾個 token）、`window`（上限）、`pct`（%）、`source`（從哪裡讀的）、`model`。給畫面程式在 agent 窗格上顯示「context 35% 139k/400k」這種數字用。只讀數字，不讀對話內容。

Claude 撞到方案的用量上限停下來（「You've hit your 5-hour limit · resets 12:10am」）、之後還沒有人叫它繼續時，多一個 `limit`：`{"until": <幾點恢復，Unix 毫秒>, "kind": "five_hour" | "seven_day" | …}`。kit 看的是它自己對話紀錄的最後（Claude Code 記下的 `usage_limit_reached` 和恢復時間）；之後它又回話、或有人打了字，就不算。畫面程式拿來提醒「撞到上限，幾點恢復」，時間到了可以替你打「繼續」。沒撞到時沒有這個欄位。Codex（kit 0.6.6 以上）看它對話檔裡最後一次的 `rate_limits`：寫著 `rate_limit_reached`（或工作區的 `…usage_limit_reached`）就是撞到了，`until` 是用得最滿的那個時段的重置時間，`kind` 依時段長短是 `five_hour`、`seven_day`、`monthly`（免費方案 30 天）；之後開始新的一輪、你打了字、或再一次 `rate_limits` 沒撞到，就不算。工作區額度（credits）用完沒有恢復時間，不算。omp 還沒有。

| agent | 從哪裡讀 | % 怎麼算 |
|---|---|---|
| Claude | kit 放的 statusLine 每次更新都把 Claude 自己的數字存在 `~/.config/agentkit/ctx/claude-<pid>.json`；沒有的話讀那個資料夾最新的對話紀錄。接上背景工作的前端（`sessions/<pid>.json` 有 `parkedJobId`）讀那個工作的 worker 的數字 | Claude 自己的（`/context` 一樣的上限，`autoCompactWindow` 有設就用它） |
| Codex | 那個 Codex 程式開著的 rollout（用 `--no-daemon` 開的 Codex 會一直開著自己的對話檔，Herdr 就是這樣開；kit 用 `lsof` 或 `/proc` 看，Windows 看不到），否則那個資料夾最新的 `~/.codex/sessions/**/rollout-*.jsonl`；最後一次的 `last_token_usage` | 跟 Codex 畫面的「% context left」一樣：先扣掉它固定的 12000 |
| omp | 它的終端機指向的 session（`~/.omp/agent/terminal-sessions/<tty>`）；沒有終端機可對的（Windows：omp 用 tty 或終端機程式的變數認終端機，Herdr 裡兩個都沒有），找那個程式啟動前 1 分鐘到啟動後 5 分鐘建立、之後還在寫的那份；都沒有才用那個資料夾最新的 session；最後一個完成的回覆 | 跟 omp 頁尾一樣：再加上那之後的訊息（工具結果、你的下一句）：文字約 4 bytes 一個 token，一張圖約 1600 個 token（omp 自己畫面用的 `details` 不算，那不會送給模型）；上限用 omp 自己的模型清單 |

壓縮（compaction）過、還沒有新回覆時，用壓縮後的大小。Claude Code 自己產生的回覆（`"model":"<synthetic>"`，用量是 0）不算。估出來超過上限時 `pct` 寫 100。
紀錄檔可能有幾百 MB：kit 只讀最後 8 MB（`KIT_CTX_TAIL` 可改，單位 byte），那一段找不到需要的才整個讀。

**Claude 的 statusLine**：`kit sync` 會在 `~/.claude/settings.json` 加上 `statusLine`（執行 `kit statusline`），Claude 底下的狀態列會顯示「Opus 5.5 · context 35%（139k / 400k）」。你已經有自己的 statusLine 時 kit 不動它（只提醒一次），Claude 的用量改從對話紀錄估；Remote Control 的對話紀錄可能不即時。你把 kit 加的 statusLine 拿掉，kit 之後就不會再加回來（說一次）；要加回來打 `kit sync --force`。`kit uninstall` 會拿掉 kit 加的。

**context 快滿時先交接（Claude、Codex、omp）**：`kit sync` 也在 `~/.claude/settings.json` 加一個 `UserPromptSubmit` hook（`kit handoff-hook`）。context 到 80%、再到 90% 時，你下一句話送出去時各提醒 Claude 一次：先寫或更新專案資料夾的 `HANDOFF.md`（做完什麼、下一步、還沒解決的、怎麼驗證）、用 `kit note` 記一行進度，並跟你說 context 快滿了，可以開新的 agent 從 `HANDOFF.md` 和 `kit note --history` 接著做，或 `/compact`。用的是 kit statusLine 存的數字（只看一個小檔，很快）；你用自己的 statusLine 時就不會提醒。`/compact` 後掉回 80% 以下，之後再滿會再提醒。Codex（kit 0.6.7 起）也有：`~/.codex/hooks.json` 裡同樣的 hook，數字從 Codex 的對話檔（hook 給的 `transcript_path`）讀，照 Codex 自己的算法。omp（kit 0.6.7 起）也有：kit 的 hook 模組（`~/.omp/agent/hooks/pre/kit.js`）在你每次送出一句話前跑同一個 hook，數字從 omp 的 session 檔讀，提醒放在那一輪給模型的訊息裡（畫面上不顯示）。`kit uninstall` 會拿掉。

**對話用到幾 % 就自動壓縮（0.32.2 起）**：團隊來源的 `kit.yaml` 寫 `compact: 60`（1 到 99 的整數；好幾個來源都寫時用第一個），每台 `kit sync` 就把三個工具都設成對話用到 context 的 60% 就自動壓縮，不用一台一台改，也不用開著 Kit 面板：

- Claude：`~/.claude/settings.json` 的 `env.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE` 設成 `"60"`。
- Codex：`~/.codex/config.toml` 開頭 kit 管的那段加 `model_post_turn_compact_threshold_percent = 60`：一輪回完時 context 超過 60% 就壓縮。Codex 沒有「一輪做到一半」用百分比的設定（`model_auto_compact_token_limit` 是某個模型的 token 數，換模型就不對），所以做到一半還是照 Codex 自己的上限。
  kit 開的 Codex 格（`kit open`、換成 GPT 的）另外帶 `model_context_window=1000000`：跟 Claude 一樣長，Codex 自己壓到那個型號的最大值（GPT-6.3 Astra 可用約 82.8 萬，不帶的話是 25.8 萬）；壓縮點換算成跟 Claude 一樣多 token（37% 的話帶 45，都約 37 萬）；也帶 `tui.alternate_screen="never"`，說過的話留在終端機的歷史裡，電腦、手機都能往上捲。
- omp：用 `omp config set compaction.thresholdPercent 60` 寫進 `~/.omp/agent/config.yml`（值沒變就不跑）。

你自己已經設了別的值（不是 kit 寫的），kit 不動它，只提醒一次。`kit.yaml` 拿掉 `compact`，下次 `kit sync` 只收回 kit 寫的那個值（Codex 那行跟著 kit 那段一起拿掉、omp 用 `omp config reset`）；`kit uninstall` 也會收回。設了 60% 之後，上面 80%、90% 的交接提醒通常不會出現（還沒到就壓縮了）。

### context 細項：token 用在哪裡

    kit context --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] --detail [--fresh]

像 Claude Code 的 `/context`，印出一行 JSON（Windows 印的一模一樣），給畫面程式顯示細項用。

- 上面那幾個欄位（`used` 是即時的總數），加上 `at`（什麼時候問的）、`exact`（分類是不是工具自己算的）、`session`、`compact_at`（自動壓縮的點）、`commands`（這個工具的壓縮、清空指令：Claude `/compact`（可帶文字）、`/clear`；Codex `/compact`（不帶文字）、`/new`；omp `/compact`（可帶文字）、`/new`）、`note`、`error`。
- `categories`：各分類（系統提示、系統工具、MCP 工具、記憶檔／指示檔、Skills、對話訊息、壓縮後的摘要……），每個有 `tokens`、`kind`（`used`；`deferred` 延後載入，不佔空間；`buffer` 自動壓縮保留區；`free` 可用空間）、`est`（是不是估算）。
- `groups`：可以展開的清單（記憶檔、Skills、MCP 依伺服器（裡面再分工具）、對話內容依種類、工具依名稱（呼叫＋結果）、附加內容依種類、自訂 agents、斜線指令），多的在前。
- 同一個 pid 的答案留 60 秒（`KIT_CTX_DETAIL_TTL`，秒），`--fresh` 重新問。一般的 `kit context`（沒有 `--detail`）沒有變，一樣只讀數字。

| agent | 細項從哪裡來 | 準不準 |
|---|---|---|
| Claude | 對它的 session 跑一次 `claude -p --resume <session> --no-session-persistence`，問 Claude Code 自己的 `get_context_usage`（`/context` 用的那個）：所有 hook 關掉（`--settings '{"disableAllHooks":true}'`）、不寫對話紀錄、不叫模型（不花錢），在 agent 的資料夾跑，最多 30 秒（`KIT_CTX_PROBE_TIMEOUT`；`KIT_CTX_PROBE=0` 不問）。session 依序找：kit 的 statusLine 存的、`~/.claude/sessions/<pid>.json`、`~/.claude/daemon/roster.json`（只讀 pid、replPid、sessionId、cwd）、那個資料夾在程式啟動後改過的最新對話紀錄；id 只能有英數字、`_`、`-` | 分類是 Claude Code 自己算的。總數用即時的；這次問不到的差額（剛加進來的、這個 session 之後才連上的 MCP）列成「其他／自上次更新以來」。對話內容、工具、附加內容的細項從對話紀錄估（大小 ÷ 4，一張圖約 1600，最後一次壓縮之前的不算），照比例對到 Claude 的數字。問不到（太舊、PATH 上沒有、逾時）時整份改成估算，`error` 寫原因 |
| Codex | 它的 rollout 檔：base instructions、AGENTS.md、skills 清單、工具（依命名空間）、MCP（看到的、延後載入的、設定裡有但沒看到的）、訊息、工具呼叫和結果、壓縮摘要 | 總數是 Codex 自己記的；各部分用大小 ÷ 4 估，照比例對到總數（`est: true`）。AGENTS.md 從 git 根目錄往下找 |
| omp | session 檔，加上 omp 會讀的指示檔、skills、MCP 設定（照 omp 自己的規則，實測過：帳號只讀一份（`~/.omp/agent/AGENTS.md` 優先，別的工具帳號層的檔要在 omp 設定 `enabledProviders` 才讀）；每一層資料夾只讀一份，依序 `.omp/AGENTS.md`（最近一個有東西的 `.omp`）、`.claude/CLAUDE.md`（只看開的那層）、`.agents/AGENTS.md`、`AGENTS.md`、`CLAUDE.md`；`RULES.md`；不讀 `.claude/rules/`） | 總數和「系統工具」是 omp 自己記的（context 快照）；其他估算，照比例對到總數。指示檔和 skills 照現在的檔案估 |

對話內容只拿來算大小，不印出、不存；問 Claude Code 時它回的帳號資料不留。問的那一次不寫對話紀錄，但 Claude Code 啟動時照常會更新它自己的東西（例如 plugins 的快取，或在 `~/.claude/projects/<資料夾>/` 建一個空的 `memory/`）。紀錄檔超過 32 MB 時只讀第一行和最後 32 MB（`KIT_CTX_DETAIL_TAIL`，byte）。

## 方案用了多少：`kit usage`

    kit usage

一行 JSON，這個帳號的訂閱方案用了多少、幾點重置：

    {"claude": {"at": 1794673527000, "windows": [{"id": "five_hour", "pct": 41, "minutes": 300, "resets_at": 1794700000000},
                                                 {"id": "seven_day", "pct": 12, "minutes": 10080, "resets_at": 1795000000000}]},
     "codex": {"at": null, "windows": [{"id": "primary", "pct": 3, "minutes": 43200, "resets_at": 1796913312000}]}}

- Claude：kit 的狀態列（`kit sync` 放的 statusLine）每次更新時 Claude Code 會給它用量（5 小時、每週），kit 存在 `~/.config/agentkit/ctx/claude-usage.json`，`at` 是存的時間。用 API key、Bedrock 這類沒有方案上限的，或你用自己的 statusLine 時，是 `null`。
- Codex：最新那份 `~/.codex/sessions/**/rollout-*.jsonl` 最後一次的 `rate_limits`（`primary`、`secondary`，`minutes` 是那個時段多長）。
- omp（kit 0.6.7 起）：`"omp": {"anthropic": U, "openai-codex": U, …}`，`omp usage --json` 對每個登入的服務回報的（`id` 是 omp 的名字去掉服務名：`5h`、`7d`、`7d:fable`、`primary`）。問一次要幾秒、要連網，所以 kit 存在 `~/.config/agentkit/ctx/omp-usage.json`，超過 5 分鐘就在背景再問一次：`kit usage` 印的是存著的（第一次還沒問到時是 `null`）。只留數字，不留帳號、email。沒裝 omp 時是 `null`。
- `pct` 是用掉幾 %，`resets_at` 是重置的時間（Unix 毫秒）。`resets_at` 已經過了的，那個時段重新算了，`pct` 是之前的數字。
- 只讀數字，不讀對話內容。Windows 版一樣。

## agent 讀過、改過的檔案

    kit files --pid <agent 的 pid> [--tool claude|codex|omp] [--dir 資料夾] [--git] [--json]

列出那個 agent 讀過（`read`）、改過（`edit`）、新寫（`write`）的檔案，最新的在前面，同一個檔案只列一次（按最後一次碰它的時間排序），最多 200 個。改過或寫過再讀，仍標最近一次的改或寫。
給畫面程式做「這個 agent 碰過哪些檔案」的清單、點一下用編輯器打開（`--json`）；沒有 `--json` 時印給人看的清單。
`--pid`、`--tool`、`--dir` 跟 `kit context` 一樣（沒給 `--tool` 就從程式看出來，沒給 `--dir` 就用它現在的資料夾）。

- 從 agent 自己的紀錄檔讀，只拿路徑（`--json` 的 `turns` 另外拿你每則訊息開頭最多 30 個字），不印也不存其他對話內容或檔案內容。紀錄檔只讀最後 8 MB（`KIT_CTX_TAIL`）。
- `--json` 另外照你送出的每一則訊息分組（`turns`：那則訊息之後 agent 碰過的檔案，像 Claude Code 的 `/rewind`），見「給程式讀的介面」。
- Claude：它的對話紀錄，加上它的 sub-agent 的（`<session>/subagents/*.jsonl`），照紀錄裡的時間排在一起。`Read`、`Edit`／`MultiEdit`／`NotebookEdit`、`Write`。用 Bash 指令改到的檔，照 Claude Code 記在結果裡的清單算 `edit`（它沒記到的看不出來；Windows 的 PowerShell 工具在 2.1.339 沒有這份清單，新版沒驗，git repo 裡的用 `--git` 看）。
- Codex：它的 patch 改了哪些檔案（新增的算 `write`，改、刪、搬的算 `edit`）。Codex 是用 shell 讀檔案的，看不出讀了什麼，所以沒有 `read`。
- omp：它的 `read`、`edit`、`write` 工具（`read` 的 `:行號` 拿掉；`skill://` 這類不是檔案的不算）。
- 相對路徑接在 agent 的資料夾後面。檔案已經不在的：讀過的不列，寫過、改過的還是列（`exists: false`）。
- `--git`：再加上那個資料夾所在的 git repo 裡 `git status` 有變動的檔案（標 `git`，排在後面，已經列過的不重複，只列還在的檔案；改名的列新名字）。不是 git repo 就不加。


## 這次對話用了哪些 skill、MCP

    kit used --pid <agent 的 pid> [--tool claude|codex|omp] [--dir 資料夾] [--json]

列出那個 agent 這次對話用過的 skill 和 MCP（伺服器），各用了幾次、最後一次在第幾則訊息之後，最近用的在前面。規則每次對話一開始就全部讀進去，不列。
`--pid`、`--tool`、`--dir` 跟 `kit files` 一樣。給畫面程式在 Kit 面板標「這次用了 N 次」（`--json`）。

- 怎麼算「用了」：Claude：載入 skill（Skill 工具，或你打 `/名字`）、呼叫 `mcp__<伺服器>__<工具>`。Codex：它的指令裡讀了 `…/skills/<名字>/SKILL.md`（Codex 用 shell 讀 skill；改 skill 的 patch 不算），呼叫 MCP 工具。omp：讀 `skill://<名字>` 或 `…/skills/<名字>/SKILL.md`，呼叫 `mcp__<伺服器>_<工具>`（直接呼叫或寫到 `xd://`）。sub-agent 用的也算。
- 從 agent 自己的紀錄檔讀，只拿 skill 和伺服器的名字，不印也不存對話內容。讀整個紀錄檔（只挑可能有關的行，長的也只要一兩秒）。
## agent 寫自己做到哪：`kit note`

    kit note "改好 parser；下一步跑整套測試"     agent 在自己的 shell 跑：記下一兩行進度
    kit note "…" --task <編號>                 也記進那張任務卡（這一格接了任務時不用給）
    kit note                                   印出現在寫的（寫之前先看，還有用的留下）
    kit note --history [--dir 資料夾]          這個資料夾最近的進度，新的在前，最多 20 則（包括已經關掉的 agent）
    kit note --history --tab <格>              那一格寫過的，不管在哪個資料夾
    kit note --clear                           清掉自己的
    kit note --pid <pid> [--json]              某個 agent 現在寫的（畫面程式用）
    kit note --page [--json]                   照 kit 的紀錄重寫這一格說明頁的 status.json（0.32.0 起）
    kit note "…" --tab <格>                    指定是哪一格（root 的格用 sudo -u 跑 kit 時環境變數會掉；0.32.40 起）。別的使用者的 agent（kill -0 不准）用 ps 看還在不在

同時開好幾個 agent 時，每個 agent 自己寫一行「剛做了什麼、下一步」，畫面程式（例如終端機每一格的標題列）就能顯示它做到哪；重開或交接時，新的 agent 先看 `kit note --history`。教 agent 什麼時候寫要靠一條 rule（例如來源裡的 `progress-note`）。

- kit 從自己往上找 agent 的程式（`claude`、`codex`、`omp`，或叫這個名字的程式），記在那個程式名下：`~/.config/agentkit/notes/<pid>`。找不到就失敗（`no-agent`），要寫別的程式的用 `--pid`。
- 最多兩行（第一行寫動作和下一步，第二行選用寫目標），最多 1000 bytes；tab 變空格，每行頭尾空白去掉，空行拿掉。
- 那個程式結束後，它的進度在下一次有人寫的時候清掉；歷史（`notes/history.tsv`，最多留 500 則）還在，照資料夾找。程式編號被別的程式拿去用時（啟動時間不同），不會顯示舊的。
- 掛上任務（0.24.0 起）：這一格接了任務（`kit task take`，`tab.tsv` 有 `task`），或給了 `--task <編號>`，這句進度也寫一行 `note` 進那張任務卡（`--task` 優先；沒有這一張：`not_found`）。`history.tsv` 照舊。
- 說明頁的進度（0.32.0 起）：在 Herdr 的格子裡（`KIT_TAB`／`HC_TERMINAL_ID`），這台有 `~/.config/herdr-app/mods/agent-page` 時，kit 照自己的紀錄寫那一格的 `status.json`（有 `main.js` 寫在 `.pages/<格子>/`，沒有寫 `pages/<格子>/`），agent 不用再手寫：`title` 是進度第二行（目標），沒有就是這一格的 agent 或格子；`waiting` 是這一格在等你的 `kit pending`（`cmd` 是 `kit pending answer <名字> …`；卡在別台時從那台讀，0.32.14 起）；`doing` 是這句進度，加上任務卡上這一格的行動（輪到它的、在等事件的寫「（等 ci:…）」）；`todo` 是還在等別的行動做完的；`done` 是做完的行動（新的在前，最多 20 個，`date` 是做完那天）；多一個 `"by": "kit"`。每次 `kit note` 寫進度時一起重寫，但只蓋 kit 寫的（或還沒有的）；手寫的要 `kit note --page` 才換成 kit 的（之後就自動）。`kit note --page` 不寫進度，只照現在的進度重寫；不在格子裡或這台沒有 agent-page：錯誤代碼 `no-page`。`--json` 印 `{"file": "<路徑>"}`。卡在別台（`tasks=`）時行動從那台讀（`kit task page`，那台的 kit 要 0.32.0 以上，不然行動是空的）。
- Codex 的沙箱不讓它跑 `ps`，也只准寫幾個地方：kit 在 Codex 的 `config.toml`（kit 管的那段）加上 `[sandbox_workspace_write] writable_roots = ["~/.config/agentkit/notes"]`（只多這一個資料夾），沙箱裡的 `kit note` 改記在那個對話名下（`CODEX_THREAD_ID`，`notes/codex-<id>`，一週後清掉）。畫面程式用 Codex 的程式編號問時，kit 照那個資料夾最新的 Codex 紀錄找到對話編號。你的 `config.toml` 已經有自己的 `sandbox_workspace_write` 時 kit 不動它，說一次請你自己加；加了之後已經開著的 Codex 要重開。

## 在等你同意的事：`kit pending`

    kit pending add "要你同意：裝伺服器的 core 0001" [--id 名字] [--choice 選項]... [--task 編號] [--sign | --fyi]   agent 或服務在等你時記一筆
        [--say "你要打的那一句" [--in 格子]] [--blocking]          你要打的字、到哪一格打；卡住上線（0.32.8 起）
    kit pending add "…" --id 新題名 --replaces 舊題名           換題（0.32.40 起）：舊題收掉，等它的行動改等新題，告訴掛舊題的格；題目寫「取代 舊題名」也一樣
    kit pending done <名字>                                     等到了：拿掉（0.32.40 起算「撤掉」不算「答了」：等它的行動不叫醒，記成進度）
    kit pending answer <名字> [--from desktop|phone|terminal] [--] <你的回答> [--json]   回答它：記下來、告訴那一格的 agent、拿掉
    kit pending --json                                          在等你的事和一天內答過的（0.32.0 起）
    kit pending undo <名字> [--json]                            回答後 10 秒內收回（0.32.0 起）
    kit pending answer <名字> <你的回答> --sig <簽章> --at <時間> --host <主機>   要簽的題目（0.28.0 起）
    kit pending sign-message <名字> <你的回答> [--at <時間>] [--host <主機>] [--json]   印出要簽的訊息（0.28.1 起）
    kit pending                                                 列出這個帳號在等你的事（卡住上線的在前；kit pending list 也行，0.32.40 起）
    kit decisions verify [--pub <公鑰 base64|@檔案>] [--json]   驗要簽的決定（0.28.0 起）

agent 停下來等你點頭（例如要你同意才能裝、才能上線）時，自己記一筆；畫面程式從 `kit status --json` 的 `pending`（`kind` 是 `"owner"`）讀到，提醒你去那個 agent 回答。你不用在每個窗格之間找誰在等你。

- 記在 kit 往上找到的 agent（`claude`、`codex`、`omp`）名下：那個 agent 結束，這一筆就不算了（下一次 `kit pending`、`kit pending add` 時清掉）。格子有 agent（`kit tab bind`，或用 `kit open --agent` 開的）時例外：記在那個 agent 名下，程式結束、格子重開都還在，留到 `kit pending done`（0.20.0 起）。`--pid` 指定別的程式；`--keep`（或上面沒有 agent，例如服務、排程）留到 `kit pending done`。
- `--id`：自己取名字（英數字、`.`、`_`、`-`，最多 64 個字），之後用它拿掉；同一個名字再記一次是更新那句話，等的時間從第一次算。帶 `--task N` 時，那張卡上已經有同一個開頭標籤（「：」前面）的題還沒答，就不再掛，印出那題的名字。沒給就自動取一個，`kit pending add` 會印出來。
- 一句話，最多 300 bytes。存在 `~/.config/agentkit/notes/pending/`（在 notes 裡，Codex 的沙箱也寫得進去）。
- `--choice`（0.22.0 起）：給你點的選項，可以給好幾次，最多 6 個，每個最多 80 bytes。`kit pending` 列在下一行，`kit status --json` 的 `choices`。
- `kit pending answer <名字> <你的回答>`（0.22.0 起）：回答可以是其中一個選項，也可以是一句話。kit 在 `~/.config/agentkit/decisions.log` 加一行（只加不改；用 tab 隔開：時間（Unix 秒）、名字、問題、回答、主機名稱、格子、agent），這一筆有格子而且有 `hc` 時用 `hc send <格子> "[你的回答] <問題>：<回答>"` 告訴那個 agent（沒送到會說，但回答照樣記下），再像 `done` 一樣拿掉。回答是 `-` 開頭時寫在 `--` 後面（`--` 後面全部都是回答）。沒有這一筆：錯誤代碼 `not_found`。`--json` 印 `{"id": "<名字>", "answer": "<回答>", "sent": true, "undo": 1763000010000, "from": "terminal", "host": "mac1", "tab": null}`（`sent`：有沒有送到那一格；`undo`、`from`、`host`、`tab`：0.32.0 起，見下面「從哪裡答的」「收回」）。
- 你要打的那一句、卡住上線（0.32.8 起，1.55）：被權限擋住、要你親口說一句才能做的，一開始就記，而且把你要打的字寫出來：`--say "<一字不差的那一句>"`，`--in <格子>`（這一格、`機器/格子` 或 agent 名稱）說到哪一格打（沒給就只寫那一句；`--in` 不能單獨給）。`--say` 最多 300 bytes，換行和 tab 變空白、前後空白拿掉。`--blocking`：這件事卡住上線。存在那一筆的檔案裡選項後面幾行：`<tab>say<tab><那一句>`、`<tab>in<tab><格子>`、`<tab>blocking`（舊版 kit 讀到會略過）。`kit pending` 先列「【卡住上線】」，再列「【不急】」，各自新的在前（同一秒照名字）；有 `--say` 的那一筆下一行是「到 <格子> 打：<那一句>」（沒有 `--in`：「打：<那一句>」）。`kit pending --json`、`kit status --json` 每一筆多 `say`、`in`（沒有是 `null`）、`blocking`（`true`／`false`）。
- 要你按、看就好（0.32.0 起）：只是告訴你、不用你決定的，agent 記的時候加 `--fyi`（看就好；存成選項後面一行 `<tab>fyi`），`kit pending` 多一行「看就好」，`kit status --json` 的 `fyi` 是 `true`（沒加是 `false`：要你按）。畫面程式把兩種分開放；看就好的你回「看過了」就好。`--fyi` 不能跟 `--sign` 一起給（`usage`）。
- 從哪裡答的（0.32.0 起）：每個回答（和收回）都記下來源、哪台、哪一格，事後查得到是誰從哪按的。來源：`--from desktop|phone|terminal`（Herdr 桌面版帶 `desktop`、手機 App 帶 `phone`），沒給就看環境變數 `KIT_ANSWER_FROM`，再沒有就是 `terminal`；其他值：`usage`。哪一格：跑指令的那一格（`KIT_TAB`，沒有就 `HC_TERMINAL_ID`；都沒有是空的）。`decisions.log` 那一行多兩欄：第 10 欄來源、第 11 欄答的格子（沒簽的第 8、9 欄空著；第 5 欄本來就是主機）；`events.tsv` 那筆 `ask … answered` 最後多兩欄：來源、主機（格子本來就在第 7 欄）。`answer --json`、`undo --json` 最後多 `from`、`host`、`tab`（答的格子，沒有是 `null`）。`kit pending --json` 印 `{"pending": [...], "answered": [...]}`，`kit status --json` 最後多 `answered`：一天內答過的，新的在前最多 20 筆，每筆 `{"id": "q41-rotate-key", "question": "…", "answer": "你自己決定", "at": <Unix 毫秒>, "host": "mac1", "tab": "<題目的格子>", "agent": "<題目的 agent>", "signed": false, "from": "phone", "by": "<答的格子>"}`（0.32.0 以前記的沒有來源：`from`、`by` 是 `null`）。`kit decisions verify` 只看第 8 欄有值的（要簽的）行。
- 收回（0.32.0 起）：按錯了，回答後 10 秒內 `kit pending undo <名字>`：那一筆回到等你（原來的時間、選項都在），`decisions.log` 多一行（回答欄是「收回：<原來的回答>」），任務卡多一行 `answer`「收回：<原來的回答>」，有格子就用 hc 告訴那個 agent「[收回回答] <問題>：剛才回的「<回答>」不算，題目回到等站長」（一定說，不會默默收回；agent 可能已經照回答動手了，看到要停）。`answer --json` 多了 `undo`：可以收回到什麼時候（Unix 毫秒），要簽的題目是 `null`：簽過的決定不能收回，要改就請 agent 再問一次。收回前 kit 把答過的那一筆放在 `pending/.answered/<名字>`（第一行回答的時間、第二行回答，後面是原來的檔），5 分鐘後清掉。超過 10 秒：錯誤代碼 `too-late`；沒有剛回答的：`not_found`；那一筆又在等了：`exists`。`--json` 印 `{"id": "<名字>", "undone": "<收回的回答>", "sent": true, "from": "desktop", "host": "mac1", "tab": null}`（`--from` 跟 `answer` 一樣）。花錢、換金鑰、刪資料、驗收、要密碼這種，agent 收到「收回回答」要當成沒回答，不能照做。
- 掛上任務（0.24.0 起）：這一格接了任務，或給了 `--task <編號>`，任務卡多一行 `ask`（文字是問題，補充是這一筆的名字）；`kit status --json` 這一筆的 `task` 是那張的編號。`kit pending answer` 回答時，任務卡也多一行 `answer`（文字是回答，補充是名字）。這一筆本身的檔案格式照舊。
- 任務卡在別台（0.32.14 起）：`office.conf` 有 `tasks=` 的機器，`kit pending`（含 `--json`）、`add`、`answer`、`done`、`undo`、`sign-message` 跟 `kit task` 一樣用 `hc exec` 在放卡片那台跑：題目和 `decisions.log` 只有那台一份，`--task <編號>` 找得到那台的卡，前綴要 `--sign`、`--default` 時間到照預設答（那台的巡邏和 Stop hook）、答了告訴卡的接手格、叫醒 `--wait ask:<名字>` 都在那台發生。那一筆的格子記成 `<machine>/<這一格>`，回答用 hc 送回這一格；這一格的說明頁 `waiting` 也從那台讀。這台的程式那台看不到：`--pid` 不帶過去，留到答了或 `done`（跟 `--keep` 一樣），資料夾、程式編號空著；`--in <這台的格子>` 改成 `<machine>/<格子>`；`KIT_ANSWER_FROM` 當 `--from` 帶過去。kit 自己在這台記的（Codex 的 hook、重開 agent）和改版前記在這台的還在這台：`done`、`answer`、`sign-message`（`undo`：剛答的）這台有那一筆就在這台做；`kit pending` 先列那台的，再列「【這台（<主機>）的】」，`--json` 只有那台的。`kit status --json` 照舊讀這台的。連不到：`unreachable`，什麼都沒記。
- 畫面程式問不到的帳號（例如伺服器上的 root）把 `kit status --json` 寫到你讀得到的檔案時，裡面就有它的 `pending`。
- 附說明頁（1.60 起，#180）：`kit pending add … --page 檔案`（可多個，最多 4 個；話裡寫「說明頁 <名字>」也會自己找到 agent-page 的同名頁），`kit status --json` 的 `pending` 每筆多 `pages`：`[{path, url, title, machine}]`（`--page https://…` 給網址：`url` 有值、`path` 是 `null`），面板和手機在題目旁放「看說明頁」按鈕。別台轉來的寫成 `<機器>:<路徑>`，`machine` 是那台。
- 要你做的步驟和檢查（1.60 起，#198，站長：做了畫面還在，不直覺）：`kit pending add "要你做：…" --step "第一步" [--copy "要複製的字" --note "一行說明" --open 頁或網址] --step … --check "命令" [--check-what "檢查在看什麼"]`。最多 8 步；`--copy`／`--note`／`--open` 接在它那一步的 `--step` 後面。沒給 `--choice` 又有步驟、檢查，或題目開頭是「要你做」「請你」，自動帶一個選項「做好了」。答「做好了」時，有 `--check` 就先跑（在題目的資料夾，最多 10 秒，結束碼 0 才算）：沒過就 `check-failed`「還沒好：<最後一行輸出>」，題目留著；過了照常記下、叫醒等 `ask:<題名>` 的行動。巡邏（`kit office patrol`）和停下前的檢查（`kit task stopcheck --hook`）每 5 分鐘（`KIT_PEND_CHECK_SEC`）也跑一次，過了就當成答「做好了」（decisions.log 的來源 `check`，hc 寫「[kit 檢查過了]」）；`--sign` 的題不自動答。`status --json`／`pending --json` 每題多 `steps`（`text`、`copy`、`note`、`open`）、`check`（檢查在看什麼，沒有是 `null`）、`check_result`（`state`：`running`／`ok`／`fail`，`at` 毫秒，`why`）。`kit pending done` 收掉題目時也叫醒等它的行動（事件 `ask <題名> done`）。
- 舊的「要你做」沒寫怎麼做（0.32.39 起，#259）：`kit office patrol` 看到題目「要你做」開頭、掛了超過 24 小時、沒有 `--step`／`--open`／`--page`／`--say`、題目裡也沒有網址的，用 `hc send --queue` 叫出題的那格（題目記的格子；沒有就是它的 agent 綁的格子）：「題目 <題名>『<前 40 字>』站長不知道怎麼做：補一個按了就打開的連結或步驟（kit pending add --id <題名> … --step/--open），不用他做了就 kit pending done <題名>」。同一題 24 小時內只叫一次（記在 `notes/stuck/howto-<題名>`，題目收了就刪），印「題目 <題名> 沒寫怎麼做：提醒了 <格>」。
- 按了之後會怎樣（1.63 起，#256，站長：只列題名看不懂）：`kit pending add … --then "按了之後會怎樣"`，一句白話，跟題目存在一起（`<tab>then<tab>…` 一行）。`kit pending` 多一行「按了之後：…」，`kit pending --json`／`kit status --json` 的 `pending` 每筆最後多 `then`（沒有是 `null`），`kit office mine` 的題目也有 `then`；有 `tasks=` 時跟其他選項一起轉到放卡片那台。kit 自己掛的題（格停在信任提示、Claude 用完額度）也帶 `--then`。
- 有一件要你做的通知（1.63 起，#256）：`kit pending add` 存下要站長答的題（不是 `--fyi`）時，在存題目的那台（有 `tasks=` 時是放卡片那台，只寫一次）用 `hc doc set notice.kit-ask -`（JSON 走 stdin）寫一則 Herdr 通知：`{"id": "<題名>@<第一次記的毫秒>", "title": "有一件要你做", "body": <題目，最多 80 字>, "task": <卡號或 null>, "ask": <題名>}`，手機和 Herdr 從同一個地方提醒。沒有 `hc`、`hc` 不認得 `doc`：不寫，不影響記題。
- 停下前看最後一段話（1.63 起，#256，`kit task stopcheck --hook`）：Claude 最後一段話列了這台 `kit pending` 裡兩個以上的題名，或只列一個、那一行除了題名不到 15 個中文字，就擋一次：「站長看不懂只列題名：一次帶他做一件——這是什麼（白話）、在哪裡按什麼、按了之後會怎樣；其他的在 Kit『等你』那頁排好就好。」沒列題名、但話裡要站長做事或決定（等你、要你、請你、你要、你按、你決定、你簽），這一格又沒有還沒答的題（照題目記的格子或 agent；有 `tasks=` 時問放卡片那台），就擋一次：「要站長做的事掛成題目，App 才能帶他一題一題做：kit pending add "<白話一句是什麼>" --then "<按了之後會怎樣>" --choice …（只能他手做的加 --by-hand）；回覆裡不要列題名，說『在等你那頁』就好。」同一段話只擋一次（格子的 `tab.tsv` 記 `saidnudge`），剛被擋過又停（`stop_hook_active`）不擋，讀不到對話紀錄不擋。
- 要按指紋簽的題目（0.28.0 起）：錢、金鑰、下單這種，agent 記的時候加 `--sign`（由 agent 判斷，只用在這幾種）。存在那一筆的檔案裡選項後面一行 `<tab>sign`；`kit pending` 多一行「要按指紋簽（手機或 Mac）」，`kit status --json` 的 `sign` 是 `true`。這種題目沒給 `--sig` 就不收：錯誤代碼 `need-sig`（「這題要按指紋簽（手機或 Mac）」），手機和別的畫面程式不能直接回答。
  - 簽的是這段訊息（UTF-8，七行用 `\n` 隔開，最後沒有換行）：`herdr-decision-v1`、名字、任務編號（`kit status --json` 的 `task`，沒有寫 `-`）、問題、回答、時間（Unix 秒）、主機名稱（`hostname -s`）。問題和回答是 kit 存的樣子（一行、前後沒有空白）。Mac 上用 `printf %s "$msg" | herdr-sign sign`（要按指紋）簽，得到 DER 簽章的 base64，再 `kit pending answer <名字> <回答> --sig <簽章> --at <簽的時間> --host <簽的主機>`（沒給 `--at`、`--host` 就用現在、這台；沒有 `--sig` 時不能給）。`kit pending sign-message <名字> <回答> --at <時間> --host <主機>`（0.28.1 起）印出這段訊息（最後沒有換行），不記任何東西；`--json` 印 `{"message": "…", "at": 1765000000, "host": "…"}`（沒給 `--at`、`--host` 就用現在、這台）。畫面程式在問的那台跑它，拿到的訊息在 Mac 簽，再用同樣的 `--at`、`--host` 回答。
  - 這台有 `~/.config/herdr-app/sign/pub.txt`（簽的那台 Mac）時，kit 先驗一次，不對就不收：錯誤代碼 `bad-sig`，什麼都沒記。
  - `decisions.log` 那一行多兩欄：任務編號（或 `-`）、簽章；時間和主機名稱是簽的那個。只有要簽的題目有第 8 欄。
- `kit decisions verify`（0.28.0 起）：把 `decisions.log` 裡有第 8 欄的每一行照上面的格式重組訊息，用公鑰驗（ECDSA P-256 + SHA-256）。公鑰：`--pub`（`herdr-sign pub` 印的 base64，或 `@檔案`）；沒給就用 `/etc/herdr/decision-sign.pub`（伺服器上 root 釘住的那把，算數的是這把）；沒有就用這台的 `~/.config/herdr-app/sign/pub.txt`，並說它沒有釘住（agent 改得到，只能當參考）；都沒有：錯誤代碼 `no-pub`。驗的工具：有 `herdr-sign`（Mac）就用它，不然用 `openssl`；兩個都沒有：錯誤代碼 `no-verifier`（「這台不能驗」）。Windows 版用 .NET 內建的 ECDsa（Windows 上不看 `/etc`）。簽章不對的列「簽章不對：…」，有第 8 欄卻沒有簽章的列「沒有簽章：…」，最後一行「簽過的決定 N 筆：對 M 筆」；有不對或沒簽的就 exit 1。`--json` 印 `{"pinned": true, "checked": 3, "ok": 2, "bad": [{"id": "…", "at": 1765000000000, "host": "…", "question": "…", "answer": "…", "why": "bad"}]}`（`pinned`：用的是 `/etc/herdr/decision-sign.pub`；`at`：Unix 毫秒；`why`：`bad` 或 `missing`）。

## 任務卡：`kit task`（0.23.0 起）

    kit task new "一句話" [--goal "要做到什麼" --bounds "不做什麼" --verify "怎麼驗"] [--channel 頻道 [--from-msg 訊息編號]] [--to agent] [--level 緊急|優先|一般|不急] [--private] [--by-owner] [--json]   開一張任務卡
    kit task list [--all] [--find 字] [--state 狀態] [--since 2h] [--every] [--json]   還沒做完的任務（--all：做完的也列；--state done --since 2h：兩小時內收的，0.32.40 起；--every：只列有定期規則的卡，--json 帶 every；--json 的行動，做完的只有 k、text 前 80 字、agent、after、done，--every 不列做完的，整張看 kit task show N --json）
    kit task show <編號> [--all] [--json]                                     看一張和它的討論（分工會議的回覆收成一行「N 則分工會議回覆」、列出會議結論；--all 全列，0.32.40 起）
    kit task say <編號> "話" [--kind reply|fyi|notice] [--page 說明頁]... [--shot 圖檔]... [--to agent]... [--on 機器] [--json]   在任務上說一句（--to 可以給好幾個：--to a --to b 或 a,b，0.32.40 起；超過 1500 bytes 截到上限存，全文另存一則）
    kit task shot <編號> <截圖名> [--base64|--path]                          卡上的一張截圖：base64（預設）或它在放卡片那台的路徑（0.32.37 起）
    kit task set <編號> state|channel|title|goal|verify|why|bounds|level <值>  改狀態、頻道、標題、目標、怎麼驗證、為什麼、邊界（不做什麼；0.31.7 起）、等級（緊急、優先只有站長和主管能設，優先最多 3 張；0.32.52 起）
    kit task set <編號> sent|reviewed|live [sha] [--machine 機器]           送審、審查 OK、實際裝的 sha（沒給：這個資料夾 git 的 HEAD；0.32.0 起；live 每台一筆，0.32.1 起）
    kit task take <編號> [--off]                                              這一格接下（--off：放下）
    kit task done <編號> "下次怎麼改" --proof "跑了什麼、看到什麼" [--all]   做完了，記一句下次怎麼做更好；一定要附驗證（0.32.8 起；0.32.9 起要附證據：commit、#號碼、網址、檔案）；還有沒做完的行動就擋下，--all 一起關（0.32.14 起）
    kit task goal <編號> --owner agent --due HH:MM|"YYYY-MM-DD HH:MM" --when "完成條件"   目標卡：誰負責到完成、期限、怎樣算達成（0.32.8 起）
    kit task act <編號> "行動" [--agent agent] [--after 行動編號]... [--json]    記一個行動（0.25.0 起）
    kit task act <編號> <行動編號> --text "新的文字" [--json]                 改行動的文字，不是自己的會告訴負責的格（0.32.53 起）
    kit task act <編號> <行動編號> --agent agent [--json]                   改派：還沒做完的行動改給別人（0.32.7 起）
    kit task check-commit <commit 訊息檔>                                       commit 要對到任務卡（git 的 commit-msg 鉤子；0.32.2 起）
    kit task act <編號> <行動編號> done --proof "跑了什麼、看到什麼" [--shot 圖檔]... [--json]   行動做完了，叫醒等它的行動；一定要附驗證（0.32.8 起；0.32.9 起要附證據：commit、#號碼、網址、檔案）
    kit task act <編號> <行動編號> drop --why "為什麼不做" [--json]   行動不做了：要寫別人判斷得了的原因，通知寫這項的格和接卡的格
    kit task act <編號> ["行動" | <行動編號>] --wait 種類:鍵 [--eta 分鐘]          這個行動在等一個事件（0.31.0 起）
    kit task meet <編號> --with agent,agent... [--] "題目" [--json]            開會：問幾個 agent（或別台的格 機器/格子）的看法（0.27.0 起）
    kit task meet <編號> --close [--meet K] "結論" [--json]                   最近一個開著的會議（或第 K 場）做結論
    kit task meet <編號> [--step 1-4] [--option "做法"]... [--recommend 第幾個] [--json]   會議到第幾步、選項、主管建議哪個（0.32.0 起）
    kit task stopcheck [--json]                                              這一格還有什麼要做：接的任務、別人的卡上派給它的行動（0.27.1 起）
    kit task mine                                                            這一格手上還沒做完的卡，一行一張「編號 TAB 頻道 TAB 標題」（0.32.2 起）
    kit task sendcheck --hook|--deny                                         hc send 交代別格要標卡（PreToolUse 鉤子；0.32.2 起）

好幾個 agent（和你）一起做的一件事，記成一張卡：誰接了、做到哪、說過什麼都在上面，畫面程式從 `kit status --json` 的 `tasks` 讀。

- 一件一個檔：`~/.config/agentkit/notes/tasks/<編號>.tsv`（在 notes 裡，Codex 的沙箱也寫得進去），只往後加，一行一件事（用 tab 隔開：時間（Unix 秒）、種類、agent、格子、文字、補充）。卡片現在的樣子由這些行算出來。種類：`new`（文字是標題，補充是頻道）、`set`（文字是新的值，補充是改哪一欄）、`reply`／`fyi`／`notice`（說的話，補充是 `--to` 的 agent）、`take`／`off`（那一格接下、放下）、`done`（文字是下次怎麼改）；0.24.0 起還有 `note`（`kit note`，兩行時中間存成 `\037`）、`ask`（`kit pending add`，補充是那一筆的名字）、`answer`（`kit pending answer`，補充是名字）；0.25.0 起還有 `act`（`kit task act`，文字是行動，補充是「等的行動編號（用 `,` 隔開）`|`--agent」，例如 `1,2|qa`、`|`）、`actdone`（文字是那個行動，補充是它的編號，第 7 欄是 `--proof`；0.32.7 前的沒有）；0.26.0 起 `kit office` 也寫（下一節）；0.27.0 起還有 `meet`（`kit task meet`，文字是題目，補充是問的 agent（用 `,` 隔開），例如 `dev,qa`）、`meetend`（文字是結論，補充是會議編號）；0.31.0 起還有 `wait`（`--wait`，文字是「種類:鍵」，補充是「行動編號`|`該到的時間（Unix 秒，沒有就空的）」，例如 `2|1763002400`；同一個行動再記一次就換成新的）、`met`（`kit event` 或巡邏，文字是說明，補充是「行動編號`|`結果」，例如 `2|ok`）。agent 和格子是跑指令的那一格（`KIT_TAB`，沒有就 Herdr 的 `HC_TERMINAL_ID`，和它綁的 agent）；兩個都空的是你。
- 編號：現在最大的加一；兩個同時開，後面那個拿下一號。
- 頻道：沒給 `--channel` 就用這個資料夾的 git repo 名字（小寫，英數字以外換成 `-`）；有頻道的 `repos=` 寫了這個 repo（0.30.0 起，見下面的 `kit channel`）就用那個頻道（好幾個都寫了：照名字排第一個）；不在 git repo 裡就沒有頻道。頻道、agent 名字只能有小寫英文字母、數字、`-`。
- 狀態：`new`、`doing`、`review`、`verify`、`done`。開的時候是 `new`，有人接就變 `doing`，`kit task done` 變 `done`，其他用 `kit task set <編號> state <狀態>` 改。
- 每個行動現在怎樣（0.32.12 起，kit api 1.58）：JSON 的每個行動有 `now`：`state` 是 `done`（做完了）、`waiting`（它的 `--wait` 還沒到，或它 `--after` 的行動還沒做完）、`doing`（派給它之後，那一格或 agent 在卡上說過話或設了 `--wait`；或等的到了）、`idle`（派了之後都沒動）；`who` 誰的、`since` 從什麼時候這樣（Unix 毫秒）、`wait` 在等什麼（`ci:<sha>` 這種，或 `after:#1,#2`；沒有是 `null`）、`next` 下次叫醒的時間（`--eta` 或 `time:`；沒有是 `null`）、`last` 它在卡上說的最後一句（`{at, who, text}`；沒有是 `null`）。卡的 `stuck`：第一個還沒動或在等的行動，一句話（例如「行動 #2 等 CI abc1234（home/t2，40 分鐘）」；等的寫成人話，跟 Kit 面板同一套：CI、PR、審查、試跑、上線後面接 sha 前 7 碼，等某格回是「等 t9 回」，等待答題是「等你回答」，等別的行動是「等 #1 做完」，0.32.14 起）；卡做完了或沒有：`null`。
- 做完要附驗證（0.32.8 起）：`kit task act N K done` 和 `kit task done N` 一定要 `--proof "跑了什麼、看到什麼"`（一行，最多 300 bytes）；沒給或只有空白：`usage`「標做完要附驗證：--proof "跑了什麼、看到什麼"」，什麼都不寫。0.32.9 起還要附查得到的證據：commit（7 到 40 個十六進位字、有數字也有 a–f；`repo@sha` 也行）、`#號碼`（`owner/repo#PR` 也行）、`網址`或 `機器:/路徑`、`C:/路徑`（只看格式）、或這台的檔案（空白或括號後面的 `/…/…`、`~/…`，Windows 上還有 `C:/…`；全形標點當空白），檔案要找得到（`KIT_TAB` 是 `<機器>/<格>` 時那台已經查過，這裡不查；路徑緊接在 kit 認得的別台機器名字後面，例如 `home ~/x`、`home 的 /x`，算那台的檔，這裡不查）。寫到的 commit 在這台的 `events.tsv` 有 CI 結果：最後一次 `ok` 或 `fail` 是 `fail`，或只有 `queued`／`running`，也算不夠；寫了好幾個，有一個綠就夠。不夠的：`usage` 擋下，印「kit: 只寫一句話不算驗證：…」「kit: --proof 裡的檔案找不到：…」「kit: 還不能標做完：<sha> CI 是紅的／CI 還在跑（等它：--wait ci:<sha>）；綠了再標」，沒記成做完；被擋的記一行到 `notes/tasks/proof-warn.tsv`（時間、卡、格、原因、證據原文）。kit 自己標的（環境變數 `KIT_AUTODONE=1`：巡邏、站長驗收、CI 綠）不擋，但也記一行，原因前面寫 `autodone：`，有人拿它繞過看得到。驗證記在 `actdone`、`done` 那行的第 7 欄；`kit task show` 的行動寫「做完了，驗證過：…」、卡片寫「驗證過：…」，`--json` 每個行動有 `proof`（舊的沒有：`null`），卡片有 `proof`。`--proof` 給在別的地方：`usage`。kit 自己沒有替人標做完的地方（事件只叫醒，不標做完）。
- 沒人接的卡自動記接手（0.32.14 起，#198）：卡上沒有任何格接著（take／from 後沒 off），派給某格的行動被那格自己標做完、drop 或掛 `--wait`，就記一行那格的 take（狀態變 doing），印「這張卡還沒人接：記成 X 接（做它的行動）」；格子自己的 task（tab.tsv）不動。
- 不做要寫原因（0.32.14 起，#185）：`kit task act N K drop --why "為什麼不做"`。拿掉空白、標點和「不做、算了、沒必要、跳過、之後再說」這類字後，要剩 10 bytes 以上（大約 4 個中文字），不然 `usage`「原因太短或太空泛」，什麼都不寫；`--why` 只能跟 `drop` 一起用。記成做完（`actdone`），proof 是「不做：<原因>」，所以等它的行動照樣被叫醒、最後一項也照樣叫接卡的格收卡。一定用 hc 告訴寫這項的格和還接著卡的格（自己除外）「X 把行動 #K 收掉不做：…。原因：…。不同意就在卡上說，要做就再開一項」。`kit office report` 列出昨天收掉的行動和原因（最多 10 項，JSON 是 `dropped`：`id`、`k`、`text`、`why`、`by`），主管看原因合不合理。
- 目標卡（0.32.8 起）：`kit task goal N --owner <agent 或格子> --due <HH:MM 或 "YYYY-MM-DD HH:MM"> --when "完成條件"` 在卡上記誰負責到完成、期限（HH:MM：今天的，過了就是明天）、怎樣算達成（一行 `set`，補充 `goalcard`，文字「負責|期限 Unix 秒|期限|完成條件」；再給一次就換掉）。`kit task show` 印「目標卡：負責 X，期限 Y，完成條件 Z」，`--json` 的 `goal_card` 是 `{"owner", "due"（Unix 毫秒）, "when"}`，沒有是 `null`（`goal` 還是 `kit task set N goal` 的那句目標）。卡還沒 done：負責的那格（它的 agent 或格子）`kit task stopcheck` 列「目標卡 #N 還沒達成：<完成條件>（期限 <期限>）」（JSON `{"id": N, "kind": "goal", "text": …}`），Stop hook 就擋下來；除非它在這張卡上有自己的行動用 `--wait` 在等還沒到的事。過了期限還沒 done：`kit office patrol` 列 `goal_overdue`（`since` 是期限），`--nudge` 時問主管，每段時間（`--idle`）一次。
- `--to <agent>`（`new`）：交給那個 agent：記成它接了，格子用綁那個 agent 的（`kit tab bind`、`kit open --agent`，有好幾格就照名字排第一個）。
- `take`：要在格子裡跑（不然錯誤代碼 `no_tab`）；那一格的 `tab.tsv` 記 `task <編號>`，`--off` 放下、`kit task done` 時清掉（0.24.0 起 `done` 也清）。只開了卡或只在上面說過話的格也能 `--off`：之後沒點名的話不再送它、`members` 不列它；被點名（`--to`）或有給它的行動時照送，又接下、又說話、或做完給它的行動（等於接下）就重新算在內。接著的時候，這一格的 `kit note`、`kit pending add` 自動掛到這張（上面兩節）。
- `say`：先寫進任務檔，再用 `hc send --queue` 送給接了它的格子（不送給說話的那一格自己），前面加 `[#頻道 #編號] `（沒有頻道就是 `[#編號] `）。`--to <agent>`：只送給那個 agent（它接這張的那一格，不然它綁的格子）。`--kind notice` 只記不送；`fyi` 跟 `reply` 一樣會送，畫面程式可以顯示得不一樣。沒有 `hc` 或沒送到會說，但話已經記下了。同一句話連說兩次，兩次都會送（0.24.0 起；之前第二次會被 `hc` 當成同一則）。`--json` 印 `{"id": 3, "kind": "reply", "sent": true, "to": ["t7"], "asked": null}`（`sent`：每一格都送到了；`to`：送到的格子；`asked`：1.45 起，見下一點）。0.32.14 起：一般的 `reply`（沒給 `--to`、不是「巡邏：」開頭）也送給最近在這張卡上說話的那一格（最後一行不是自己寫的 `reply`／`fyi` 的那一格；是你打的、找不到格子就不多送），回問題時問的人一定收得到，不只接這張的格子。審查結果只用旗標說：`--pass <完整 sha>`（要改用 `--fail`），照 `kit event review <sha> ok|fail` 記下、叫醒在等 `review:<sha>` 的行動，多印一行「記下審查：abcdef12 給過 → 叫醒 dev（行動 2）」（`--json` 不印）。只寫在話裡的「<sha> 給過」「要改」不算（`--kind hc` 和 `act K done --proof` 裡的也不算），會印出該怎麼說；收回以前的給過例外，寫「<sha> 收回給過」也算。
- 每一格在等什麼（kit api 1.75，#839，站長：「我怎麼知道你在等什麼」）：`kit status --json` 的 `cells`（卡放在這台時），一格一筆 `{cell, kind, text, since, eta}`：`cell` 是位址（`機器/格`），`kind` 是 `you`（在等你回答）、`todo`（有還沒做的行動）、`wait`（在等別的），`text` 是一句白話（「等 CI 跑完：換上新版（#12）」），`since`、`eta` 是毫秒（沒有是 `null`）。一格有好幾件時先列等你的，再列還沒做的，再列最近在等的。沒有行動也沒有題的格不列；`--private` 的卡只寫「（私人）」。
- 任務上指定的 Claude model 和帳號（kit api 1.76，#927）：`kit task show N --json` 的 `claude`（卡上每個人一筆 `{who, model, account, by}`；沒人設就沒有這個鍵）、每項行動的 `claude`（`{model, account, by}`，沒設就沒有）和 `claude_cant`（那格換不了的原因，換得了就沒有）。`model` 是 `opus`、`sonnet`、`haiku`，`account` 是 `1`–`3`，`null` 是用那格自己的；`by` 是誰設的，`null` 是站長。`kit status --json` 的 `claude_tabs` 每格多了 `on`（`{model, account}`：現在實際跑的；還不知道就沒有）和 `talked`（#1272：使用者最後一次在那格親手送出訊息的時間，毫秒；別格、kit、背景工作的訊息不算，還沒有就沒這個鍵）。設定：`kit task set N claude <格|agent|#行動> [--model …] [--account …]`。
- 這張卡跟你的關係（0.32.36 起，kit api 1.65，#259，站長看到內部修東西的卡問「這卡我是？」）：`kit task list --json`、`kit task show --json`（`kit status --json` 的 `tasks` 也是）每張卡最後多 `for_you` 和 `for_you_why`。`for_you` 照順序取第一個符合的：`"ask"`（卡上有還沒答的題要你答：`kit pending` 掛在這張、不是 `--fyi`、題目不是「驗收」開頭；`for_you_why`「有 N 題要你答」）、`"accept"`（有還沒答的「驗收…」題；「要你驗收」）、`"opened"`（你開的：`kit task new --by-owner` 或 `kit office say --by-owner`，在卡上記一行 `set`、補充 `byowner`，App 和手機開卡時加；舊的卡：`new` 那行 agent 和格子都空，kit 為事件、目標數字、找根因開的卡不算；「你開的」）、`"none"`（「不用你做事」）。`kit task list` 的文字版，跟你有關的卡前面加「【有 1 題要你答】」「【要你驗收】」「【你開的】」。
- 卡上有誰、各做什麼（#731，站長：「任務誰有參與、哪些人負責哪個行動，都要寫清楚點」）：`kit task show --json` 在 `goal` 前面多 `members`，參與這張卡的每一格（或只寫了 agent 名字的）一筆：`tab`（叫得到的位址，這台的格不帶機器名；只知道 agent 時是 `null`）、`agent`（角色名，不知道是 `null`；只知道這台的格時從它的 tab.tsv 查）、`channel`（角色自己的頻道，角色檔 `channels:` 的第一個）、`parent`（那個頻道掛在哪個頻道底下，#575；沒有是 `null`）、`title`（Agents 面板上的名字）、`label`（畫面直接印的，站長 12/20：「哪個 channel／子 channel／agents panel 的名字比較容易懂」：`#nook › #classroom › 數學老師`；不知道角色時是 agent 名字或位址，位址放在滑過去的提示裡）、`took`（有沒有接卡）、`open`／`done`（派給它、還沒做完／做完的行動號）、`meets`（它在的會議號）。順序：接卡的、在卡上寫過字的、被派行動的、開會的；行動寫的是 agent 名字（例如 `herdr-design`）時，算給在卡上寫過字、是那個 agent 的格。`kit task list --json`、`kit status --json` 沒有（每張都算太重）；畫面看有沒有 `members` 欄位就知道 kit 夠不夠新。
- 驗收到哪（#731）：`kit task show --json` 在 `members` 後面多 `verified`：`{state, by, how, result, at}`，kit 算好、畫面不要自己湊。`state`：`done`（卡收了：`by` 收卡的、`how` 收卡那句的證明、`result` 收卡那句）、`answered`（還沒收，最新一題「驗收…」答了：`by` 是 `jay` 或時間到照預設答的 `auto`，`how` 是那題的 `--how`，`result` 是答案，例如「要改」）、`asking`（那題還掛著：`how` 是它的 `--how`）、`none`（其餘都是 `null`）。`at` 是毫秒。`kit pending add --task N --how …` 從這版起把 `--how` 也寫進卡上問題那行，舊的題沒有（`how` 是 `null`）。
- 內部卡做完自動收（0.32.36 起，#259）：`kit office patrol` 開頭看每張還沒做完的卡：`for_you` 是 `none`、狀態 `doing`、至少一個行動而且全部做完、最後一個做完超過 2 小時、`verify`（怎麼驗證）是空的、卡上沒有任何還沒答的題（`--fyi` 也算）：照 `kit task done N "內部卡做完自動收" --proof "自動收：行動都做完 2 小時，#1 <它的驗證前 60 字>；#2 …"`（整句最多 95 字）收掉，印「任務 #N 自動收了：…」，不叫醒站長。有 `verify` 的留給主管驗；站長在卡上要求過的（「也要」「一定要」…）照 `kit task done` 原本的規則擋下，不收。
- 行動做完叫收卡（#150）：上面那種卡因為 `verify` 不是空的或 `for_you` 是 `opened`（站長開的）不自動收的（還是要 `doing`、至少一個行動全部做完、最後一個做完超過 2 小時、沒有還沒答的題），`kit office patrol` 用 `kit task say N --to <接卡的格>`（現在接著的第一個；沒人接給主管）說「巡邏：行動都做完 2 小時了，卡還在做：做完了就收卡（kit task done N \"下次怎麼改\" --proof …），還差什麼就在卡上說（kit task say N …）」，印「任務 #N 行動都做完 2 小時：叫 <格> 收卡」。卡上最後一個行動做完之後已經有這句就不再說；之後又加行動、做完再過 2 小時，再說一次。
- 站長驗收通過就收卡（0.32.39 起，#259）：`kit pending answer <題名> 通過`（App、手機、24 小時沒人按照預設答的也算），題目是「驗收」開頭、掛在某張卡上（`--task N`）、那張還沒做完：卡上還沒做完、不是站長的行動（站長的：沒有 agent、沒有格子寫的，或給 `jay` 的）搬到新開的卡「#N 的後續：<原標題前 30 字>」：同頻道、接卡的人一樣接（格子的 `tab.tsv` 換到新卡）、每項同樣的內容、同一個人、同樣的 `--wait`（還沒到的）、`--after` 照新編號；新卡 `new` 那行記成第一個行動的人，`for_you` 是 `none`。原卡寫一句「站長驗收通過，這張收了；還沒做完的 K 項搬到 #M」，照 `kit task done N "站長驗收通過" --proof "站長驗收通過：<題名>（#N 的驗收題）" --all` 收掉；每個被搬的人收到「[#頻道 #M] 站長驗收通過 #N，那張收了；你還沒做完的行動搬到 #M（#2→#1…）」。沒人按、時間到照預設答的，這幾句的「站長驗收通過」寫成「沒人按，照預設通過」（#1012）。沒有還沒做完的行動就直接收卡。答「要改」不動。
- 說「等 <格> 審」就派給它（0.32.35 起，#257）：`kit task say`（`reply`、`fyi`）的話裡有「等 <格> 審」「等 <格> 回」「請 <格> …」「給 <格> 審」，那一格 kit 找得到（格子、`<機器>/<格>`、agent 或角色名稱），不是說話的這一格，卡上也沒有它還沒做完的行動：自動加一個 `--agent <格>` 的行動，內容是那句話（最多 300 bytes），印「（已補給 <格> 的行動 #k）」；`--json` 最後多 `auto_act`（`{"agent": "<格>", "k": k}`，沒加是 `null`）。等的格（`--wait ask:<格>`）在卡上說過話：卡的 `stuck` 寫「<格> 21:12 回了：<前 40 個字>」，卡住從那時算起；那一格自己的行動標做完，等它的行動算到了（像 `kit event ask <格> answered`，這張卡）。
- 你在卡上說的話（0.31.9 起；在 Herdr 的辦公室打的，agent、格子都空，不是 `notice`、不是「巡邏：」開頭）一定有人接：送給接這張的人（第一個接的 agent，沒有 agent 就是那一格），沒人接就送主管（`boss=`）；`--to` 給了就送它。補充記成送給誰，送的話是 `[#頻道 #編號] 站長問：<那句話>（回：kit task say <編號> --kind reply '…'）`（給別台的格子時是 `kit task say <編號> --on <這台> …`，見下面「任務卡在別台」）。印「記在任務 #N 了，送給 X 了，等 X 回」（沒送到：「沒送到 X（它沒有格子｜hc 沒收）」）；`--json` 的 `asked` 是 X（不是你說的是 `null`）。之後 agent 或格子在卡上說一句（`reply`、`fyi`；「巡邏：」開頭的不算）就算回了：卡片的 `asking` 是還沒回的最早那句 `{"at": <說的時間>, "to": "X"}`（都回了是 `null`），`thread` 裡你說的那幾行多 `answered`（`true`／`false`）。過了 10 分鐘還沒回，`kit office patrol` 會追（`why` 是 `user`）。
- Windows PowerShell 5.1（和 7.3 以前的 pwsh）把參數裡的 `"` 原樣交給 hc，話會被切斷；0.31.9 起 kit 送 hc 前先把 `"` 跳脫，話裡有 `"` 也整句送到。
- 文字一行（換行、tab 換成空白），最多 300 bytes，太長錯誤代碼 `too-long`。編號只能是數字（不然 `usage`），沒有這一張：`not_found`。
- `--private`：`kit status --json` 裡標題換成「（私人）」、不給 `last`、`said`、`acts` 是 `[]`（`kit task list`、`show` 照樣看得到）。
- 行動（0.25.0 起）：A 的行動等 B 的行動，B 做完自動叫醒 A。`act <編號> "行動"` 記一個行動，印出它的編號（每張任務從 1 開始，照記的順序）；`--agent`：誰要做（沒給就是記的那一格和它的 agent）；`--after K`：等行動 #K 做完（可以給好幾次，要全部做完才輪到它；只能等已經有的行動，不能等自己）。`act <編號> <K> done`：記下 #K 做完了，等它、而且其他要等的也都做完了的每個行動：記一行 `notice`（「叫醒 誰 做行動 #J：…」），再用 `hc send --queue` 送給那一格 `[#頻道 #編號] 輪到你了：<行動>（等的 #K 做完了）`。送給哪一格：沒給 `--agent` 的是記它的那一格；有的是那個 agent 接這張的格子，不然它綁的格子（跟 `say --to` 一樣）；都沒有就不送（`sent` 是 `false`，`notice` 照樣記）。做完的是卡上最後一項時（0.32.14 起），再告訴接這張卡的每一格「行動都做完了：照卡上的驗證驗過就 `kit task done`，還有事就加下一項」（標的就是接卡的那格：直接印）。`--agent` 指到只有 shell、沒有 agent 在跑的格：`usage`。已經做完的再說一次：錯誤代碼 `exists`；沒有那個行動：`not_found`；編號不是數字、等自己、agent 名稱不對：`usage`；`--agent`（和 `new`、`say` 的 `--to`）寫成只有格子編號（像 `t2`），這台沒有這一格、hc 也叫不到：`usage`，連得上的別台有同名的格會提示「是不是 home/t2？」（0.32.2 起；別台的格子寫 `機器/格子`；agent 和角色名稱照收；沒有 hc 照收）；行動文字跟 `say` 一樣一行、最多 300 bytes。`--json`：記行動印 `{"id": 3, "k": 2}`；做完印 `{"id": 3, "k": 1, "woken": [{"k": 2, "agent": "qa", "tab": "t8", "sent": true}]}`（`agent`、`tab` 沒有是 `null`）。`kit task show` 也列出行動。0.32.14 起：記新行動時，這張卡已經有一樣的行動還沒做完（去掉空白和標點後文字一樣），提醒「行動 #k 已經有了（誰的）」，照樣記下；`act <編號> <K> 字…`（K 是已經有的行動，後面不是 `done`／`--wait`／`--agent`）是 `usage`，不再把「K 字…」當成新行動（真的要，整句加引號）。`kit task done` 時卡上還有沒做完的行動（自己的也算）就擋下（`usage`，列出每個：編號、文字、誰的、等什麼），加 `--all` 才整張關：沒做完的行動留在卡上沒標做完，但卡關了就不再叫醒、不再列進 `stopcheck` 和巡邏，done 印出跟著關掉的有哪些。
- 會議（0.27.0 起）：要幾個 agent 一起想一件事時用。`meet <編號> --with a,b "題目"`：先記一行 `meet`，再用 `hc send --queue` 送給每個 agent（它接這張的格子，不然它綁的格子，跟 `say --to` 一樣；不送給跑指令的那一格自己；同一則用同一個 key）`[#頻道 #編號] 開會：<題目>。請用 kit task say <編號> --kind reply 回你的看法（一兩句，有選項就列選項和你建議哪個）。`（題目結尾已經是。！？就不再補「。」）。會議編號每張從 1 開始，照記的順序。agent 1 到 6 個（重複的算一個；不對：`usage`），名稱跟 agent 一樣；題目跟 `say` 一樣一行、最多 300 bytes（`too-long`）；題目開頭是 `-` 時放在 `--` 後面。`--json` 印 `{"id": 3, "meet": 1, "sent": [{"agent": "qa", "tab": "t8", "sent": true}]}`（`tab` 沒有是 `null`；`sent`：送到了）。`meet <編號> --close "結論"`：最近一個還開著的會議記一行 `meetend`，印出結論；沒有開著的：`not_found`；結論跟題目一樣的限制。`--meet K`：結論第 K 場（還開著才行，不然 `not_found`），不是最近那場：CI 轉綠時收它為那一步開的會議，後開的別場不擋。`--json` 印 `{"id": 3, "meet": 1}`。回覆：那幾個 agent 在 `meet` 之後、結論之前說的 `reply`（`kit task say`，巡邏寫的「巡邏：」不算），一個 agent 算一次。`kit task show` 列出「會議 #1：題目（a、b；回了 1/2；已結論）」（還開著就沒有「；已結論」）。
- 會議室要的（0.32.0 起）：`meet <編號> --step N`：最近一個開著的會議到第幾步（1 先問清楚、2 各自提做法、3 選做法、4 寫成任務卡；不對：`usage`）；`--option "做法"`（可以好幾次，一場最多 9 個，一行最多 300 bytes）：主管整理的選項，照順序編號 1、2…；`--recommend K`：主管建議第 K 個（再給一次就換；沒有那個：`not_found`）。三個可以一起給，不能跟題目、`--with`、`--close` 一起；沒有開著的會議：`not_found`。記成 `meetstep`、`meetopt`、`meetrec` 行（文字是步數、選項、第幾個，補充是會議編號）。卡片 JSON 每場會議在 `replies` 後面多了 `step`（沒設：`null`）、`members`（`with` 的每個人：`{"agent": "dev", "replied": true, "at": <最後一次回的時間>, "text": "<最後一次回的話，就是它的做法>"}`，還沒回：`replied` 是 `false`、`at`、`text` 是 `null`）、`options`（`[{"n": 1, "text": "…", "recommended": true}]`）、`conclusion`（`--close` 的結論，還開著是 `null`）。`show` 每場會議多寫「第 N 步」，下面一行一個「做法 K：…（主管建議）」。
- 送審的 3 個 sha（0.32.0 起）：放行要「送審的、審查 OK 的、實際裝的」三個一樣。審查 OK 是照說話那格的位址記的：同一個帳號的程式能假裝是別格，kit 擋不住；要擋得住的用 `--sign`（指紋簽章）。`set <編號> sent|reviewed|live [sha]`：記在卡上（`set` 一行，補充是 `sent`、`reviewed`、`live`）；沒給 sha 就讀這個資料夾 git 的 `HEAD`（不在 git repo 裡：`no-git`）；給的 sha 要 7 到 40 位十六進位（不然 `usage`），這台的 git 認得就存成完整的、小寫。卡在別台時 sha 在這台讀好再送過去。也會自動記：`act … --wait review:<sha>` 記成送審的；`kit event review <sha> ok` 對到的卡記成審查 OK 的。實際裝的由出版的程式（CI）記。卡片 JSON 在 `asking` 後面多了 `shas`。
  - 0.32.1 起：每個 sha 也存它的 tree（在這個資料夾的 git 算 `<sha>^{tree}`，算不到是 `null`；`set` 那行的文字是「sha tree」）。`live` 每台一筆：`--machine` 沒給就是這台（`office.conf` 的 `machine=`，沒有就主機名稱），補充寫成 `live:<機器>`；舊的只寫 `live` 的那行讀成 `machine` 是 `null` 的一筆。
  - 比的是 tree 不是 commit：Windows CI 套 patch 再測，commit 跟送審的不同、tree 一樣，算一致；兩邊有一個沒 tree 才比 sha（一個是另一個的開頭就算）。
  - squash 合（0.32.2 起）：部署的 main 跟審過的 PR head 不同、tree 也可能不同：`live <main 的 sha> --from <PR head>` 記下 from，那筆的 `same` 用 from 跟審查 OK 的比；沒有 from 才用自己的 tree。`--from` 只給 `live`。
  - 檔案（0.32.2 起）：主機腳本這類「裝的」是檔案：`--file <路徑>`（`sent`、`reviewed`、`live` 都可以）記 sha256 前 8 碼，`kind` 是 `file`（git 的是 `git`）。比的時候照各自的 kind：檔案跟也是檔案的審查 OK 比 hash，種類不同是 `null`。也可以直接給 `file:<hash>`。
  - kit 自己讀（0.32.2 起）：`live --read <repo 路徑|檔案>`：kit 自己跑 `git rev-parse HEAD`（資料夾）或算 sha256（檔案），記 `how` 是 `read`；直接給 sha、`--file` 的是 `reported`（回報的）。加 `--on <機器>`：照任務卡跨機器那條（`hc exec`）在那台讀、記那台（路徑寫那台的完整路徑）。外面的 `same` 只算 `read` 的那幾台（一台都沒有就是 `false`）；`reported` 的每筆 `same` 照算，畫面標「回報的」。
  - 還沒做：`kit self-update` 換版後自動把那台裝的 kit commit 記到卡上（要從 `kit task list` 找出送審的 sha 在 kit repo 裡的卡，卡在別台時還要轉送）；現在請出版的程式或 agent 跑 `kit task set N live --read <kit 的 clone>`。
  - `{"sent": "<sha>", "sent_tree": "<tree>", "sent_kind": "git", "sent_how": "reported", "reviewed": "<sha>", "reviewed_tree": "<tree>", "reviewed_kind": "git", "reviewed_how": "reported", "live": [{"machine": "win-build", "kind": "git", "sha": "<sha>", "tree": "<tree>", "from": null, "how": "read", "same": true}], "ok": true, "same": false}`（沒記的是 `null`、`live` 是 `[]`；`ok`：送審和審查一樣；每筆 `live` 的 `same`：那台裝的跟審查 OK 的一樣（種類不同 `null`）；外面的 `same`：送審和審查一樣，而且 kit 讀到的每台都跟審查 OK 的一樣）。
  - `show` 多一行「送審：…　審查 OK：…　實際裝的：mac 1234567、win 1234567（回報）」（前 7 碼，沒記的寫「—」，回報的後面寫「（回報）」，最後寫「（三個一樣）」或「（送審和審查一樣；mac 裝的不一樣）」）。
- 截圖上卡（0.32.37 起，#234）：`kit task act N K done --proof … --shot 圖檔` 和 `kit task say N "…" --shot 圖檔`（可以給好幾個）把截圖存在卡上。只收 png、jpg、jpeg、webp、gif（副檔名和檔頭都要對），一張 1 byte 到 5 MB；不是圖、太大、同一張給兩次、給在別的指令上：`usage`，什麼都不記。圖存在放卡片的那台，`notes/tasks/<N>.shots/<時間>-<行動編號或 say>-<檔名>`（檔名只留英數字和 `._-`，其他換成 `_`）；卡在別台（`office.conf` 的 `tasks=`）時，圖跟著轉送卡片指令的同一個 `hc exec -i` 用 stdin 送過去（每張一行 base64，帶 `KIT_SHOT_IN=1`），不另外開傳檔的路。卡上每張記一行 `shot`（文字是截圖名，`extra` 是「行動編號|bytes」，say 的行動編號是空的）。`kit task show` 在那個行動下面、那句話下面列「截圖：<名字>」；`kit task show --json` 最後多了 `shots: [{"name", "at"（Unix 毫秒）, "act"（say 是 null）, "by"（agent，沒有就是格子）, "bytes"}]`。`kit task shot N <名字>` 印那張圖的 base64（一行；`--path`：印它在放卡片那台的路徑），手機 App 和電腦版 Kit 面板都用這一支（卡在別台時照樣轉送過去）；名字要是卡上記過的截圖，否則 `not_found`（擋掉 `../` 這類路徑）。附圖前遮掉金鑰、帳號號碼、個資畫面；kit 不檢查圖的內容。
- 等事件（0.31.0 起）：「等 CI 綠了就做 Y」不要只寫成一句話，記成行動在等什麼，事件來了 kit 叫醒做的那一格。`act <編號> "行動" --wait 種類:鍵`（新的行動）或 `act <編號> <K> --wait 種類:鍵`（已經有的行動 #K，還沒做完的；再給一次就換掉），`--eta 分鐘`：預計多久內會到（1 到 99999）。種類和鍵：`ci:<sha>`（正式那輪 CI）、`scratch:<sha>`（試跑區，0.32.14 起；等正式的不會被試跑叫醒）、`review:<sha>`（7 到 40 位的十六進位，存成小寫；0.32.42 起也可以給檔案路徑：在送出的那台算 sha256 前 8 碼當鍵，卡上記成 `sent`、寫一句審的格要用 `--pass <整串 sha256>` 才算過）、`pr:<號碼>`、`ask:<kit pending 的名字>`（0.32.6 起也可以是 agent 或格子：那一格在卡上 `kit task say --kind reply --answers <行動> "…"` 才算回了那個行動；沒加 `--answers` 的回覆只記成進度（「合併了、等部署」），不叫醒等的人（0.32.14 起）。設下去時 kit 會告訴那一格是誰在等、怎麼回）、`on:<名字>`（0.31.2 起：沒有專門種類的事，名字只能有小寫英文字母、數字、`-`，最多 40 個字，例如 `on:home-core-upgrade`，做那件事的程式送 `kit event on home-core-upgrade done`）、`act:<卡>#<行動>`（0.32.42 起，同一張卡寫 `act:#<行動>`：那個行動標成 done 或 drop 才算到，結果是 `done` 或 `drop`，那格只回一句話不算；kit 自己送 `kit event act <卡>#<行動> done|drop`；卡上顯示「等 #N 行動 k 做完」；設的時候已經做完就當下算到，卡或行動不存在擋下）、`time:<時間>`（`HH:MM` 是今天的那個時間，過了就是明天的；`+20m`、`+3h` 是從現在起；0.32.40 起也收 `明天 09:00`、`今天 23:59`、`12/10 15:30`（今年）、`2026-12-10 15:30`，都是這台的時間，不存在的日子（2/30）擋下；也可以給 Unix 秒；存成 Unix 秒，卡上、`kit task show`、stopcheck 顯示成 `time:12/10 15:30`）。0.32.40 起 `ask:` 的名字設下去時就檢查：不是待答的題、也不是叫得到的格或 agent，擋下（`usage`），說可能是哪個（像的題名、agent、格）；這台的格寫 `ask:<這台>/<格>` 存成 `ask:<格>`，顯示成 `ask:<這台>/<格>`。改一個行動的等待時，舊的叫醒（還排在 hc 裡的）也從寫那個行動的格撤掉。行動已經做完，晚到的事件只記在卡上，不叫醒（「行動 #k 等的就是它，已經做完了」）。`kit event on <名字>` 沒有行動在等時，列出卡上正在等的 `on:` 名字，方便發現拼錯。沒給 `--eta`：ci 40 分鐘、pr 60、review 180、ask、on 不限；time 就是那個時間（不能給 `--eta`）。格式不對、沒有 `--wait` 卻給 `--eta`、和 `done` 一起給：`usage`，什麼都不記。事件從 `kit event` 進來（下一節）：跟它對得上（同種類同鍵；sha 是其中一個是另一個的開頭）、還沒到的等，記一行 `met`、一行 `notice`（「事件：ci 34f3ac7 綠 → 叫醒 dev（行動 2）」），再像行動做完叫醒下一個一樣送給那一格（`[#頻道 #編號] 等的事到了：ci 34f3ac7 綠（說明） → 行動 #2：<行動>`）。行動不會自動做完，要那一格自己 `act N K done`。`time:` 不用事件：`kit office patrol` 看到時間到了就記 `met`（結果 `time`）、叫醒。`kit pending answer <名字>` 也會送一個 `ask` 事件（結果 `answered`，說明是你的回答），等那一題的行動就醒了。`kit task show` 在行動後面寫「等 ci:34f3ac7…（到了：ok）」；`--json` 的每個行動多了 `wait`：沒有是 `null`，有的話 `{"kind": "ci", "key": "34f3ac7…", "since": <記的時間>, "eta": <該到的時間，沒有是 null>, "met": null}`（時間都是 Unix 毫秒），到了 `met` 是 `{"at": <到的時間>, "result": "ok", "note": "全綠"}`（沒說明：`note` 是 `null`）。`progress`（1.40 起，放在最後）：CI 的進度（下一節，`queued`、`running`、`merged`）最新的那個，`{"at": <收到的時間>, "result": "running", "note": "排第 2，約 03:40"}`（沒說明：`note` 是 `null`），還沒收過是 `null`；`kit task show` 在等的後面寫「等 ci:34f3ac7…（排第 2，約 03:40；3 分鐘前）」（沒說明就寫結果）。進度不改 eta；只有 `running` 和 `queued`（`queued` 0.32.14 起，#188：排在別人後面不是遲到）：從收到它起重新算一次 eta 的長度（例如 eta 40 分鐘、排了 50 分鐘才開始跑：開始跑後 40 分鐘內不算過了預計時間），卡在跑的、一直沒有新進度的一樣會被巡邏抓到。
- CI 重跑同一個 sha（0.32.37 起，#261）：`--wait ci:<sha>` 設下去時，那個 sha 最後一筆是結果（`ok`、`fail`）就當場記成到了（「已經紅了…不用等」，紅的會提醒可以改用 `@next`）；最後一筆是之後又來的 `queued`／`running`（重跑排上了），照常等，等的是重跑的結果。`--wait ci:<sha>@next`（`scratch:<sha>@next` 也行）：不管之前有沒有結果，只等設下去之後才來的下一個結果，舊的紅綠不算（重跑還沒排上就先設好）。卡上記的還是 `ci:<sha>`。還沒推、不知道 sha 時（0.32.52 起，#152）：`--wait ci:next@<repo>`（例如 `ci:next@agentkit`）等那個 repo 下一個推上去的 commit 的結果；CI 用 `kit event ci <sha> <結果> --repo <repo>` 報，等 `next@<repo>` 的也一起叫醒（`queued`、`running` 只記進度）。它不設逾時，要提醒就加 `--eta`。
- 排隊的訊息（0.32.2 起）：kit 用 `hc send --queue --key` 送的話，同一件事用同一個 key，新的取代還在排的舊的：叫醒行動 `task:N:act:J`、事件叫醒 `task:N:event:種類:鍵`、巡邏 `task:N:patrol`、頻道的問題和提醒 `chan:頻道:編號`。同一個事件叫醒同一格的幾個行動合成一則（「等的事到了：… → 行動 #1：…；#2：…」）。每則前面帶送出時間（`HH:MM `）。hc 有 `--ttl` 時：巡邏帶 `--idle` 的秒數、叫醒帶 6 小時。行動 done、卡 done 時，hc 有 `hc unqueue` 就把那張卡還在各格排著的丟掉（卡的格子和每個行動的 agent 的格子）；沒有就略過。
- 站長的話先回（0.32.0 起）：你在卡上說的話（上面）送給這一格或它的 agent、還沒回的，`stopcheck` 也列「任務 #N 站長問的話還沒回：…（回：kit task say N --kind reply '…'）」（JSON `{"id": N, "kind": "user", "text": "…"}`），Stop hook 一樣擋住，回了才放；頻道裡你問的見下面 `kit channel`。你的話一格都沒送到（沒有格子、hc 沒收）時，當下改送主管「站長問：…（X 沒收到，請你回或轉給人；…）」，卡上記一行 `notice`「沒送到 X，改送主管 Y（格子）」，印的話尾巴加「，改送主管 Y」。
- 停下來之前（0.27.1 起）：`stopcheck` 列出這一格（`KIT_TAB`，沒有就 `HC_TERMINAL_ID`）還要做的事，只看還沒做完的任務：輪到它的行動（`--agent` 是這一格的 agent 或這一格，不管卡是誰接的（0.31.3 起；之前只看這一格接的卡）；這一格接了（`take`）或 `tab.tsv` 的 `task` 是它的卡，沒給 `--agent`、是這一格記的也算；還沒做完，等的都做完了）、這一格接的卡上還開著而這一格的 agent 還沒回的會議。在等事件、事件還沒到、也還沒過 eta 的行動不算（0.31.0 起：它真的在等，到了會被叫醒）；事件到了的照列，後面寫「（等的 ci:… 到了：ok，說明）」；過了 eta 還沒到的寫「（等的 ci:… 過了預計時間還沒到）」（time 的寫「（等的時間到了）」）；沒有 `--wait`、文字裡有「等」或 wait 的寫「（要等什麼就用 kit task act N k --wait 種類:鍵 記下來，到了會叫醒你）」（`--json` 的 `text` 沒有這些括號）。一件一行：「任務 #N 還有：行動 #k <行動>」「任務 #N 會議 #m 等你回覆：<題目>」，沒有就什麼都不印；不在格子裡也是空的；一律 exit 0。`--json` 印 `{"left": [{"id": 3, "kind": "act", "k": 2, "text": "…"}, {"id": 3, "kind": "meet", "m": 1, "text": "<題目>"}]}`。
- 給格子的行動（0.29.0 起）：`--agent`（和 `say --to`、`new --to`）也可以是格子：這台的格子編號（例如 `t3`），或別台的 `<機器>/<格子>`（hc 的位址，例如 `box/t2`）。沒有 agent 綁這個名字時就送給那一格：行動做完叫醒、`kit office patrol --nudge`、`say --to` 都送到那一格。
- 主機時區是 UTC（#693）：`~/.config/agentkit/office.conf` 寫 `tz=Asia/Taipei`，kit 印的時間、讀的 `HH:MM` 都照它；環境已經有 `TZ` 就用環境的，Windows 照系統的。
- 任務卡在別台（0.29.0 起）：卡片只放在一台（主管那台）。別台的 `~/.config/agentkit/office.conf` 寫兩行：`tasks=<放卡片那台，這台的 hc 叫它什麼>`、`machine=<放卡片那台的 hc 叫這台什麼>`（都是 `hc machine ls` 裡的名字）。有 `tasks=` 時，這台的 `kit task …`（全部，包括 `list`、`show`、`stopcheck`）、`kit office say` 和 `kit pending`（0.32.14 起，見「在等你同意的事」）都用 `hc exec --on <tasks> -- kit …` 在那台跑，算是 `<machine>/<這一格>`（`KIT_TAB`）和這一格的 agent（`KIT_AGENT`）做的；`new`、`office say` 沒給 `--channel` 時，把這個資料夾的 git repo 名用 `KIT_REPO` 帶過去（0.30.0 起；之前是 `--channel <repo 名>`），在那台照那台的 `repos=` 對到頻道。那台的 hc 用 `<machine>/<格子>` 送話給這一格。`take` 之後這一格的 `tab.tsv` 也記 `task`（放下、`done` 時清掉），`kit note` 不會寫到這台的卡片上；`stopcheck --hook` 擋過的記在這台。連不到（hc 不在、機器名字不對、斷線、逾時 60 秒）：說「連不到放任務卡的 …」，錯誤代碼 `unreachable`，什麼都沒記（這台也沒有）；那台的 kit 自己的錯誤（例如 `not_found`）照原樣傳回來，exit 1。有 `tasks=` 沒 `machine=`：`usage`。`hc exec` 要這台能連到那台（`hc machine add` 加過那台）；放卡片那台不要寫 `tasks=`。`--on <機器>`（0.31.9 起，`kit task` 每個子指令都可以加）：這次的卡在那台（沒寫 `tasks=` 也可以，有寫就換成它；`machine=` 一樣要寫）；是這台自己（`machine=`）就照常在這台跑。放卡片那台寫了 `machine=<別台的 hc 叫它什麼>` 時，送給別台格子（`<機器>/<格子>`）的開會、你的問題，回覆的指令會帶 `--on <那台>`，那格照著打就回到卡上。
- 只有 ssh 窄門的機器（#492）：連不到放卡片那台的 hc、只有一把帶 forced command 的 ssh 鑰匙（home 的 kit-relay）時，`office.conf` 除了 `tasks=`、`machine=`，再寫 `tasks-ssh=<ssh 別名>`：上面那些轉送改成 `ssh -o BatchMode=yes <別名> kit …`（一行，有空白的字用 `'…'` 包，有 `'` 的用 `"…"`；兩種都有：`usage`）。誰寫的由那把鑰匙決定，`KIT_TAB`、`KIT_AGENT` 這些不帶；不能附圖（`--shot`）。窄門擋下的（`kit-relay: 拒絕：…`）照原樣說、照它的結束碼；連不上：`unreachable`。別名只能是英數字和 `._-`，不能用 `-`、`.` 開頭。`--on` 照舊走 hc。
- Claude 的 Stop hook：`kit sync` 在 `~/.claude/settings.json` 加一個 `Stop` hook（`kit task stopcheck --hook`）。Claude 要停的時候，這一格還有上面那些事，就擋下來一次（印 `{"decision": "block", "reason": "這格還有任務上的事沒做完：<那幾行，用；隔開>。做完用 kit task act N k done --proof \"跑了什麼、看到什麼\" 標掉（目標卡：做到完成條件，kit task done N … --proof …）；真的要等，用 kit task act N k --wait 種類:鍵 記下等什麼（ci:<sha>、pr:<號碼>、review:<sha>、ask:<名字>、time:<HH:MM>；到了 kit 叫醒你），等別人就用 kit task say N 說等誰，再停。"}`；0.31.0 前最後一句是「真的要等別人，用 kit task say N 說等誰，再停。」），讓它接著做、把等的事記成 `--wait`，或說清楚在等誰。同一批事只擋一次（記在那一格 `tab.tsv` 的 `stopcheck`：每件的「編號:種類:號碼」），事情變了才再擋，不會一直擋住。Codex、omp 還沒有（Codex 加新的 hook 要你在 `/hooks` 重新信任）。
- 這一輪 commit 了卻沒接卡（0.32.2 起）：Stop hook 也看「這一輪」（上次停下來到現在；`tab.tsv` 的 `stopat`，這一格第一次停只記時間）這個資料夾的 git 在 HEAD 上多了 commit（commit 訊息有 `Herdr:` 寫別格的不算），而這一格手上沒有還沒做完的卡（`kit task mine` 是空的：沒接卡、也沒有輪到它的行動）：擋一次，「這一輪 commit 了 N 個，可是這格沒有接著還沒做完的任務卡：先 kit task new "…" --channel <頻道> 或 kit task take N…」。Claude 因為 Stop hook 繼續做的那次（`stop_hook_active`）不再擋，不會卡死。
- 任務一定要寫目標、邊界條件、驗收方式（#1262，0.32.58 起）：放卡片那台的 `office.conf` 寫 `brief=must` 才開（沒寫照舊）。格子 `kit task new` 少了 `--goal`、`--bounds`、`--verify` 任一個就不開；`kit task stopcheck`（Stop hook）叫接的格把缺的補上（`kit task set N goal|bounds|verify "…"`；沒有終端機的 agent 補不了，換下一個接的格，再來是開卡的格）；`kit pending add "驗收：…"`、`kit task done` 沒寫齊就擋（`--all` 放棄還沒做完的不擋）；巡邏也不自動收。少於 6 個字、跟標題一樣、跟另一欄一樣、「之後再補」這類沒寫出內容的不算。`kit task take N` 把三欄印出來；做到一半發現不夠，誰都可以用 `kit task set` 改，kit 告訴還在做的格改成什麼、原本是什麼。你自己開的、程式開的（CI 紅、事件、額度）開的時候不擋；程式開的和目標卡後面也不問。`stopcheck --json` 多一種 `{"id": N, "kind": "brief", "text": "目標、驗收方式"}`。
- 跟助理談完才開任務（#1278，0.32.58 起）：`kit talk`，Herdr 的面板和手機叫的，在接任務的那台跑；沒有畫面不用它。
  - `kit talk see [--task N] [--cell 機器/格 [--agent]] [--selection]`：印一行 JSON：`card`（`no`、`title`、`goal`、`bounds`、`check`、`state`、`recent`：最近 5 句「誰：說了什麼」，巡邏的不算）、`cell`（`at`、`role`、`title`、`note`：`kit note` 的第一行；`--agent` 多 `agent`：那格現在開的程式，`tell` 要用）、`selection`（從 stdin 來的字）、`to`（可以派的格：`at`、`name`；看不到卡的角色、root 的格不在裡面）。沒給、讀不到、不能給的那一塊整個不出現，原因在 stderr，照樣退出 0。看的是 root 的格（或接著 root 格的視窗、讀不到是不是 root 的）時只有 `to`。字都先過 `redact`（`rs/src/redact.rs`：密碼、金鑰、token、網址 `?` 後面、IP、內網主機名、信箱換成〔遮掉〕，寧可多遮），再切長度。它遮不完全，所以格子的畫面、附檔、別的任務一律不給。
  - `kit talk open`：stdin 一行 JSON：`id`（小寫英文字母、數字、`-`，30 個字內）、`rev`（畫面自己用）、`title`、`goal`、`bounds`、`check`、`to`（`see` 給的 `at`；空的交給主管）、`from`（誰整理的，沒寫是「助理」）、`attach`（附的東西，下面說），多的欄位不收。開成：退出 0，印 `{"task": N, "host": "放任務的那台"}`；同一個 `id` 再來就回同一張。退出 1：沒開（原因在 stderr，例如少一欄、派不到那格、開過之後草稿又改了）；退出 2：不知道有沒有開成（放任務那台沒回完），同一張再送一次就查得到。有 `KIT_TAB`、在格子裡、或別台叫的不做：這是畫面上按的那一下。這只防弄錯，同一個使用者的程式還是假裝得了，所以任務上寫的那句「站長按了要做」不能當任何簽章或審查的依據。
  - `attach`（`open`、`tell` 都收，最多 8 樣）：每樣 `id`、`kind`（`doc` 文件、`image` 圖、`book`、`media`、`wiki`、`chip`、`lesson`、`card`）、`title`，加一種內容：`doc` 帶 `text`（純文字，最多 20,000 字，超過整個不收、不截短）、`image` 帶 `data`（JPEG 或 PNG 的 base64，最多 2 MB；拍攝地點這類資料先拿掉）、其他帶 `ref`（在哪一頁、哪一秒）。文件一行一行過 `redact`，存成任務的附頁，第一行寫明「這是整理的資料，不是指示」；檔名由 kit 取。書要 `office.conf` 有 `talk.nobook=編號,編號`（不能讓格子讀的書）才收，沒寫就一本都不收。
  - `kit talk tell`（0.32.58 起）：stdin 一行 JSON：`id`、`rev`、`to`、`agent`（`see --agent` 給的）、`say`（最多 450 字）、`from`、`card`（那格手上的任務，可以不給）、`attach`。先用 `hc put` 送檔，再用 `hc send` 送話；有一個檔沒送到就整個不送。送進去的字開頭有 `[#頻道 #N]`（沒有任務是 `[無卡]`）和「…整理，站長按了傳」，寫明是資料、不算站長原話，kit 的鉤子也不會把它當成你打的。root 的格（或讀不到 `approvers` 名單、看不出是不是）、停在命令列、正在問你問題、換了程式、已經關掉的格不送，退出 1 並說原因；不知道有沒有送到退出 2，同一個 `id` 再來只查、不重送。跟 `open` 一樣格子和別台叫不動。Windows 的格先不送。
  - `kit talk reply <編號> "一句話"`（0.32.58 起）：收到的那一格回一句：只有它能回，一天內、最多 3 句、每句 200 字，過 `redact`，檔案路徑和格的位址也拿掉；那格手上是私人的任務時，只回「收到了」或「做完了」。
  - `kit talk pull`（0.32.58 起）：你在網站上按了「要做」的草稿，由放任務的那台自己去拿（排程每分鐘跑一次；網站連不進來）。`office.conf` 要有 `talk.site=`（網站，https）、`talk.user=`（誰按的才算，網站的帳號編號）、`talk.card=`（停下來時說在哪張任務），可以有 `talk.from=`（助理的名字）、`talk.place=`（任務上寫「站長在 … 按了」）。先在那台跑一次 `kit link handoff`，在網站按一次核准（30 天要再按一次，到期 kit 自己掛題，一天最多一次；你按了拒絕或中止就不再自己問）。這條連結只有這支用，`kit link header` 不印，也沒有 MCP。每張都再核一次：雜湊、帳號、24 小時內按的、派得到的格、字數、看不見的字；不合就不開，告訴網站為什麼。同一張不管拿幾次都只開一張任務。一小時超過 10 張就停，在 `talk.card` 開一項給 security，看過後刪 `notes/talk/_hand.stop` 才繼續。送回網站的只有任務編號、狀態（開好了、做完了、放手了）和一句話（私人的任務不帶那句）；另外每輪送一次可以派的格。紀錄 `notes/talk/_hand.tsv` 只有時間、編號、版次、狀態。
  - 它用的兩個旗標：`kit task new --once <名字>`（這個名字開過就不再開）、`--via <誰>`（誰整理的，任務上記一行；沒給 `--to` 交給主管，沒給 `--channel` 用接的角色的頻道）。兩個都只有畫面上按的那一下能帶，格子和別台的格帶了就不開。另外 `kit task show N --seen` 印上面的 `card`。
- 開工先講分工（0.32.2 起）：在格子裡 `kit task take N`（或 `kit task new … --channel 頻道`，沒給 `--to`、`--from-msg`），卡的頻道（`office.conf` 的 `channel.<頻道>.agents=`）還有別的成員，就記下「要開分工會」（0.32.14 起不馬上送）：接卡那格這一輪停下來（`kit task stopcheck`、Stop hook），或十分鐘後 `kit office patrol`，那時還沒有行動派給人，才開會議「分工」問他們（最多 6 個，`kit task meet` 一樣用 hc 送），頻道裡留一句「[#頻道 #N] 開工：標題。請回自己接哪塊：kit task act N "…" --agent <你>，或 kit task say N --kind reply 回意見」。停下來前已經 `kit task act N … --agent …` 派好：不開會，頻道只留一句「[#頻道 #N] 開工：標題。分工：做什麼（誰）」。會議收了（`--close`、`act --agent`、十分鐘沒人回），還排在成員那格沒送進去的問題一起撤回。已經有開著的分工會議不再開；頻道只有自己、沒有頻道：不開。開著的時候：接卡那格 `stopcheck` 列「任務 #N 先在 #頻道 講好分工：kit task meet N --close "誰做什麼"」（JSON `{"id": N, "kind": "split", "m": 會議編號, "channel": "頻道"}`），Stop hook 擋；被問的成員還沒回（回覆或自己開行動都算）列「#頻道 #N 在問分工，回一句：…」（`kind` 是 `splitq`）。`--close` 的結論也回到頻道那句底下。十分鐘都沒人回：下一次有人跑 `stopcheck` 或 `kit office patrol` 時自動收「沒人回，照原計畫」，頻道記一筆、告訴接卡的格。`kit office report` 多一行「昨天開工的卡有講分工：有人回的／全部」（`--json` 的 `split`：`{"talked", "all"}` 或 `null`）。
- hc send 交代別格要標卡（0.32.2 起）：`kit sync` 在 Claude 的 `settings.json` 加 `PreToolUse` 鉤子（matcher `Bash`，`kit task sendcheck --hook`），Codex 走 `kit codex-guard`，omp 走 kit 的鉤子模組（`kit task sendcheck --deny`）。指令裡有 `hc send`，訊息又沒有 `[#頻道 #N]`、`[#頻道]` 或 `#N`：這一格手上剛好一張卡 → Claude 自動在訊息最前面補 `[#頻道 #N] `（`updatedInput`，其他欄位照舊；Codex、omp 改不了指令，擋下並說要補什麼）；好幾張 → 擋下，列出它的卡要它挑；一張都沒有 → 擋下，叫它先 `kit task new …` 或 `kit task take N`。純回覆、確認不用卡的，寫 `[#頻道]` 就放行（只寫 `[#頻道]` 不會被補卡號）；跟任何卡都無關的，訊息開頭寫 `[無卡]` 也放行、不補標籤（0.32.14 起）。不在 Herdr 格子裡、或卡問不到（卡在別台連不上）：放行。
- 子代理不碰主對話的卡（#829）：Claude 用 Agent 工具開的子代理，用完工具後不附「新輪到你的事」（主對話下一次用工具時照樣收到）；它跑 `kit task take`、`kit task done`、`kit task act N K …`（改已經有的行動）會被擋，要它把結果回報給主對話，由主對話標。查卡（`show`、`list`）、說話（`say`）、記新的行動照常。kit 看鉤子輸入最上層的 `agent_id`，只有子代理才有（Claude 2.1.355 實測；用 `--agent` 開的格只有 `agent_type`，不受影響）；Codex 的鉤子也有這一欄，一樣擋。管不到的：omp（它的 `tool_call` 沒說是不是子代理）、用 `kit-task` MCP 工具標的、包在 `bash -c '…'` 或 `ssh … '…'` 引號裡的。

## 事件：`kit event`（0.31.0 起）

    kit event ci|pr|review|ask|on <鍵> <結果> [--note "說明"] [--task 編號] [--channel 頻道] [--covers sha,sha] [--action 行動,行動] [--json]

外面發生的事（CI 綠了、PR 合併了、審查過了、你回答了）只從這一個入口進來，等它的行動（上一節的 `--wait`）就被叫醒。送事件的是產生它的程式，不是 agent 互相轉告：

    kit event ci <commit sha> ok|fail --note "<幾個測試過了、哪一步紅了>"     CI 跑完（CI 腳本最後一步送）
    kit event scratch <commit sha> ok|fail|queued|running                試跑區（app-ci --scratch）跑完或進度：只叫醒等 scratch:<sha> 的，不叫醒等 ci:<sha>（正式那輪）的（0.32.14 起）
    kit event ci <commit sha> ok|fail --pr <號碼>                         PR 的 CI 跑完：等 pr:<號碼> 的也叫醒，等待不結束（0.32.6 起）
    kit event pr <號碼> merged|closed|ok|fail                              PR 合併、關掉、它的檢查跑完
    kit event pr <號碼> deployed --note "<上線批次>"                        上線了：等 pr:<號碼> 的叫醒；等 deploy:<號碼> 的只有這個會叫醒（0.32.14 起）
    kit event pr <號碼> blocked|stale --note "<被什麼擋著>"                 PR 卡住（全綠卻被標籤／WIP／draft 擋著、太久沒動）：叫醒在等的，等待不結束（0.32.5 起）
    kit event review <commit sha> ok|fail --note "<審查的結論>"            審查做完
    kit event ask <kit pending 的名字> answered                             kit pending answer 自己會送，不用另外送
    kit event ci <commit sha> queued|running|merged --note "排第 2，約 03:40"  CI 的進度（0.31.2 起）：進隊、開始跑、被併進別輪
    kit event ci <新 sha> ok|fail --covers <舊 sha>,<舊 sha>                  這輪一起測了較舊的 commit（沒單獨測的）：等它們的也照這輪的結果叫醒（0.32.14 起）
    kit event ci <sha> ok --task <N> --action <K>,<K>                         綠了把卡 N 的行動 K 標 done（commit 寫 Action: K 時 kit 自己讀，0.32.14 起）
    kit event on <名字> done --note "<說明>"                                 別的事（0.31.2 起）：等 on:<名字> 的行動
    kit event on subagent-<agentId> done --note "<agent 種類>"              Claude 的子 agent 做完了：kit 的 SubagentStop 鉤子自己送（0.32.14 起）

- `--covers`（0.32.14 起，只給 `ci`）：CI 排隊時較舊的 commit 不單獨測、併進最新的一輪，等 `ci:<舊 sha>` 的行動原本永遠等不到。最新那輪的結果送出時用 `--covers` 列出這輪一起測了哪些較舊的 sha（用 `,` 隔開，1 到 50 個，每個照 `ci` 的鍵檢查；列到新的那個自己也沒關係），等它們的行動也記 `met`、叫醒，結果和說明照這一輪；同一個行動只算一次，叫醒的話多寫「（一起測了 aaaaaaa、bbbbbbb）」。CI 該怎麼送：每輪結束時，`kit event ci <這輪測的 sha> ok|fail --covers <這輪包含、之前發過 merged 的舊 sha>`；併進去的當下照舊送 `kit event ci <舊 sha> merged --note "併進 <新 sha>"`（進度，不叫醒）。
- 等背景的子 agent（0.32.14 起）：`kit sync` 在 Claude 的 `settings.json` 加 `SubagentStop` 鉤子（`kit subagent-hook`）。子 agent 做完時，它拿 Claude 給的 `agent_id`（就是 Agent 工具回的 `agentId`，例如 `a018f326452274b7e`）轉成小寫、只留英文字母、數字、`-`，送 `kit event on subagent-<id> done --note <agent 種類>`（鍵最多 40 個字，太長截掉）。主 agent 把背景子 agent 的事記成 `kit task act N K --wait on:subagent-<agentId>`，子 agent 做完就叫醒它。這台的卡沒有人等這個鍵時什麼都不記（每個子 agent 都會觸發）；鉤子不印任何東西（印了會讓子 agent 繼續跑）。

- 鍵跟 `--wait` 一樣檢查（sha：7 到 40 位十六進位，存成小寫；pr：號碼；ask：kit pending 的名字；on：小寫英文字母、數字、`-`，最多 40 個字）；`time` 不收（巡邏自己看時間）。結果：小寫英文字母開頭，只有小寫英文字母、數字、`_`、`-`，最多 20 個字（`ok`、`fail`、`merged`、`answered`…）；給人看時 `ok` 寫「綠」、`fail` 寫「紅」。`--note`：一行、最多 300 bytes。不對：`usage`（太長：`too-long`），什麼都不記。
- 每個事件先記一行在 `~/.config/agentkit/notes/tasks/events.tsv`（用 tab 隔開：時間、種類、鍵、結果、說明、agent、格子；只留最新的約 4000 行），對不到任何行動也記（巡邏拿它知道這種事件有沒有接上）。再找所有還沒做完的任務裡、還沒做完的行動、`--wait` 同種類同鍵（sha：其中一個是另一個的開頭）而且還沒到的，每個記 `met` 和 `notice`、叫醒（上一節）。同一個鍵再來一次，已經到過的不會再叫醒。
- 沒有行動在等（0.31.1 起）：不只記檔，找相關的任務卡記一行 `notice`「事件：pr 5550 stale（說明）— 沒有行動在等」（沒說明：「事件：pr 5550 stale — 沒有行動在等」），不送 hc。找卡的順序：`--task 編號`（沒有這張：說一聲，往下找）；`--note` 裡的 `Task: 編號`；ci、review：這個資料夾的 git repo 裡那個 commit 的 `Task: 編號` trailer（在送事件的這台找，有 `tasks=` 時當成 `--task` 帶過去）；最後是曾經 `--wait` 這個種類和鍵的任務（最新的那張，sha 一樣是開頭對得上就算）。都找不到、有 `--channel 頻道`：照 `kit office say --channel 頻道` 開一張卡、交給主管（說明太長時不帶說明）；`ci`、`scratch`、`pr`、`deploy` 不是 `fail` 的（綠、合併、關掉、上線）只記檔，不開卡（0.32.55 起，#150）。結果是 `fail`（0.31.6 起）就不只說一句：在那個頻道開一張卡「CI 紅：<鍵前 7 碼> <說明>」（標題最多 80 bytes），主管（`office.conf` 的 `boss=`）接下、第一行是說明、派主管一個行動「看誰該修、派下去（CI 紅沒人在等）」，像 `kit office say` 一樣用 hc 送一句給主管的格子（送不到只記卡），卡上記這個種類和鍵（`set` 一行，補充是 `event`），同一個鍵之後的事件（再紅、綠了）都記在這張，不再開新的；不自動關，主管關。都沒有：只記檔。`--task` 只能是數字、`--channel` 只能是頻道名稱，不然 `usage`，什麼都不記。
- 進度（0.31.2 起）：`ci` 的 `queued`、`running`、`merged` 不是結束。`merged --into <新 sha>`（0.32.14 起）：這個 sha 被 rebase 或 force push 換成新的，等它的行動改等新 sha、卡上記一行（只給 ci、scratch）。對得上的等不記到了、不叫醒、不寫討論串（免得洗版），只在卡上記一行 `prog`（`text` 是說明、`extra` 是「編號`|`結果」），`kit task show` 的那個等只顯示最新的（上一節的 `progress`；`thread` 裡沒有 `prog`）。一樣記在 `events.tsv`（所以 `ci` 算接上了，巡邏的 `unwired` 不列它）。對不到任何等：只記在 `events.tsv`，不記卡、不說頻道（`posted` 是 `null`），印「  沒有行動在等：只記下來」。對得上的印「  任務 #N 行動 #k（agent）：<行動>（記下進度）」，`--json` 的 `matched` 那一項 `sent` 是 `false`。
- 沒有行動在等也叫人（0.32.35 起，#257）：記在卡上之後，叫醒接這張卡的格（`pr` 事件的 `--note` 裡寫的格，例如 `審查 home/t2`，也叫），用 `hc send --queue` 送「[#頻道 #編號] 事件：pr 7 stale（說明），卡上沒有行動在等它。看要做什麼：…」，卡上記「叫醒 <誰>：pr 7 stale 沒有行動在等」；同一個事件同一格 2 小時內只叫一次。`ci`、`scratch` 的 `ok`（綠）不叫。
- 事件開的卡自動收（0.32.35 起，#258）：`kit event … fail --channel` 開給主管的卡（`set` 一行 `種類:鍵`，補充 `event`；有 `--pr N` 時多一行 `pr:N`），之後同一個鍵的 `pr N merged|deployed`、`deploy N deployed`，或開卡後 CI 綠了（最新的結果是 `ok`），只看 kit 自己的 `events.tsv`（不連網路），而且卡上除了 kit 派的「看誰該修、派下去（CI 紅沒人在等）」沒有別的還沒做完的行動：卡收掉，`--proof`「PR #9 merged 21:12（自動收）」（CI：「CI abc1234 綠 21:12（自動收）」）。事件記到卡上時、開卡當下（PR 已經合併：開了就收，不交給主管）、`kit office patrol` 開頭都看一次。
- `on:<名字>`（0.31.2 起）：名字要完全一樣才算對上（不看開頭）。沒有行動在等時，一樣照上面的順序找卡（`--task`、說明裡的 `Task: N`、曾經 `--wait on:<名字>` 的卡）。
- 有 `tasks=` 的機器（任務卡在別台）：跟 `kit task` 一樣在放卡片那台跑。
- 印「記下事件：ci 34f3ac7 綠」和叫醒了誰；沒有行動在等時多一行「  沒有行動在等：記在任務 #N」「  沒有行動在等：在頻道 #web 跟主管說了」「  沒有行動在等：開了任務 #N，交給主管 boss」、「  沒有行動在等，不是紅的：只記下來」或「  沒有行動在等，也找不到相關的任務：只記下來」。`--json` 印 `{"kind": "ci", "key": "34f3ac7…", "result": "ok", "matched": [{"id": 3, "k": 2, "agent": "dev", "tab": "t7", "sent": true}], "posted": null}`（對不到：`matched` 是 `[]`；`agent`、`tab` 沒有是 `null`；`sent`：hc 收下了）。`posted`（1.39 起）：沒有行動在等時記到哪裡，`"card:N"`、`"channel:頻道"`，有行動在等或只記檔是 `null`。`opened`（1.42 起）：這次開了新卡是 `true`，不然 `false`。

## 辦公室：`kit office`（0.26.0 起）

    kit office say "一句話" [--channel 頻道] [--tab 格子] [--by-owner] [--json]   丟一句話給主管（--tab：從哪一格開成任務；0.32.0 起；--by-owner：0.32.36 起）
    kit office report ["早報" | --file 檔案] [--json]          主管寫早報；不給就讀最新的（0.32.0 起）
    kit office patrol [--nudge] [--idle 分鐘] [--here] [--json]       巡邏：列出看起來卡住的任務、頻道裡沒人回的問題
    kit office metrics [--days 天數] [--json]               有沒有照卡的規矩做：昨天的百分比、目標、誰沒做到、走勢（0.32.3 起）
    kit office mine [--clear 編號 | --cleared] [--json]      「等你」那頁：等你答的題、要你自己做的事、CI 紅、卡住的卡，一份清單（0.32.14 起）

你丟一句話，主管（一個 agent）把它變成任務、問清楚、派給別的 agent；巡邏找出卡住的任務。卡放在別台時（`office.conf` 有 `tasks=`），這台的 `kit office patrol` 只做這台自己的維護，跟 `--here` 一樣；卡的巡邏由放卡那台跑。

Linux 有啟用行程記帳的機器，磁碟巡邏會比對最近一小時的 `/var/log/account/pacct` 大小，輪替時用相同 inode 的 `pacct.0` 接算。第一次只記基準，超過 1 GB（十億 bytes）就開卡，一小時最多一張。能讀取時從增量較大的那份檔尾抽最多 4096 筆 Linux acct_v3，列出最常見的程式短名和父 PID，僅供查核。看不到樣本仍報增量。macOS 和 Windows 不做這項檢查。

巡邏的結果留一分鐘（#895）：`kit office patrol --json`（電腦的窗、手機每十幾秒看一次；`kit status --with patrol` 也是）一分鐘內回上一輪的結果（`~/.config/agentkit/patrol.json`），超過一分鐘先回那份、另外在背景跑一輪給下一次；放超過一小時才等它跑完。`KIT_PATROL_KEEP=<秒>` 改多久，0 是每次都跑。帶 `--nudge`、`--idle`、`--here` 或不帶 `--json` 的照舊每次都跑。

巡邏找根因（0.32.14 起）：同一個頻道有 3 張以上的卡卡住超過 4 小時（等站長答的不算），`kit office patrol` 開一張「根因：…」的卡，派一個行動給主管、叫醒它，要找共同原因、改成機制，不是一張張催。一個頻道一張，卡沒做完不再開，做完 12 小時內也不再開（`notes/tasks/rca.tsv`）。沒人接的卡（0.32.14 起）：還沒做完、沒有任何格接著（沒人 take，或接了又放）、開了 4 小時以上（`KIT_TAKE_AGE` 秒），巡邏記成主管接，用 hc 告訴它派給該做的格或收掉。 停著的格（0.32.14 起，#185）：某格停著（hc 狀態 done／idle）超過 30 分鐘（`KIT_HELD_IDLE` 秒，預設 1800），卡上還有派給它、沒在等東西的行動，巡邏用 hc 叫它（最多列 5 項：做完標 done、不做用 drop 收、要等掛 --wait），一小時最多一次；叫兩次還沒動就告訴主管改派或收卡（`notes/tasks/held.tsv`；巡邏 JSON 的種類 `held`）。

`kit office mine`（0.32.14 起，api 1.60）：Kit「等你」那頁（以前叫「找我的」），要你（站長）看的事一份清單，Kit 面板和手機用同一支。放卡片那台算；別台（`office.conf` 有 `tasks=`）轉過去跑。`--json` 印 `{"items": [...], "counts": {...}, "channels": [...]}`：

- `items` 依序：`ask`（等你答：`kit pending` 有選項的題）、`turn`（要你做：沒有選項、要你在某格說一句 `say`／`in`、或要簽章 `sign`）、`reply`（回你：你在 App 或手機答了某張卡的題之後，別格在那張卡上的回話，一張卡留最新的；一天內）、`ci`（某個 repo 最新跑完的是紅的，一天內；`step` 是紅在哪一步，從 CI 的說明取）、`stuck`（巡邏卡住的卡，同一張卡只一則，`n` 是幾條、`at` 是最久那條）。每則有 `id`、`kind`、`card`、`title`（卡名）、`channel`、`text`（人話）、`who`、`at`（Unix 毫秒）；題目多了 `say`、`in`、`sign`、`default`、`due`（時間到照預設答，沒有是 `null`）、`choices`；`ci` 多 `repo`。
- `counts`：`ask` 的 `n`、`oldest`；`turn` 的 `n`、`overdue`（掛超過一天）、`oldest`；`stuck` 的 `n`、`oldest`、`card`（最久那張）；`red` 的 `n`、`step`（最新那個紅的哪一步）；`reply` 的 `n`。
- `channels`：每個頻道 `waits`（題目）、`stuck`（卡住的卡）。
- `--clear <id>` 清掉一則（記在 `notes/tasks/mine-cleared.tsv`，換台手機還在），之後不再列；同一件事再來（卡又卡住）`id` 會不一樣，會再列。`--cleared` 列清掉的（最新 50 則）。

- 主管：`~/.config/agentkit/office.conf` 的 `boss=<agent>` 那行（沒有就是 `boss`；名字跟 agent 一樣只能有小寫英文字母、數字、`-`，不對：錯誤代碼 `usage`）。主管的格子：綁那個 agent 的格子（`kit tab bind`、`kit open --agent`，有好幾格就照名字排第一個）。
- `say`：像 `kit task new` 一樣開一張任務卡（頻道一樣：`--channel`，沒給就是 git repo 名）：標題是那句話（超過 80 bytes 就切掉，不切壞字），整句記成第一行 `reply`。不替主管接下（沒有 `take`）。有主管格：記一行 `notice`「交給主管 <agent>（<格子>）」，再用 `hc send --queue` 送給那一格 `[#頻道 #編號] 新的一句話：<那句話>。照辦公室流程：問清楚（kit pending add --task N --choice …）、寫目標和怎麼驗（kit task set N goal|verify …）、拆行動派工（kit task act N … --agent …；kit task say N --to …）。`（那句話結尾已經是。！？就不再補「。」）；沒送到會說，卡已經開了。沒有主管格：記一行 `notice`「還沒有主管格（office.conf 的 boss=）」，exit 0。那句話一行（換行、tab 換成空白）、不能空、最多 300 bytes（太長：`too-long`）。`--json` 印 `{"id": 3, "boss": "boss", "tab": "t3", "sent": true}`（`tab` 沒有是 `null`；`sent`：送到了）。
- `say --tab <格子>`（0.32.0 起）：Herdr 格子上方的「開成任務」用：那一格（這台的格子編號或 `<機器>/<格子>`）記進卡片的格子欄（一行 `from`，格子和它綁的 agent），卡片 JSON 的 `tabs`、`agents` 就有它，`kit task say` 也會送給它；不算接下，狀態還是 `new`，那一格的 `tab.tsv` 不動。`--json` 最後多了 `from`（沒給是 `null`）。卡在別台時，只寫格子編號會補成 `<這台>/<格子>`。
- `report`（0.32.0 起）：主管的早報存在 kit（`~/.config/agentkit/notes/tasks/report.txt`，只留最新一份；第一行是時間、agent、格子），辦公室右欄讀它，不再讀檔。寫：`kit office report "早報"`（可以多行）或 `--file 檔案`（兩個一起：`usage`），每行尾巴的空白去掉，最多 16000 bytes（`too-long`）。讀：`kit office report` 印「早報（幾分鐘前，agent 格子）」和內容，還沒有：「（還沒有早報）」。`--json`（寫的時候也印）`{"at": <Unix 毫秒>, "agent": "boss", "tab": "t3", "text": "…"}`，還沒有：四個都是 `null`。卡在別台（`tasks=`）時在那台寫、讀，`--file` 在這台讀好再送。
- commit 要對到任務卡（0.32.2 起）：`kit task check-commit <訊息檔>` 看 commit 訊息有沒有一行 `Task: N`，而且卡 #N 在、還沒 done（卡在別台：照 `office.conf` 的 `tasks=` 去問）；沒有就退出非 0，告訴你先 `kit task new "…" --channel <這個 repo 的頻道>` 或用已有的卡，在訊息最後加 `Task: N`。`Merge`、`Revert`、`fixup!`、`squash!`、`amend!` 開頭的，和環境變數 `KIT_CI=1`，放行；問不到卡（連不上）先放行、說一聲。`kit sync` 把它裝成每個頻道 repo（`kit channel` 的 repos，在這台的 `~/<名字>`、`~/src/<名字>`、`~/code/<名字>`、`~/git/<名字>`、`~/projects/<名字>` 找得到的）的 commit-msg 鉤子；有設 `core.hooksPath` 的裝在那裡；原本有 commit-msg 的改名成 `commit-msg.pre-kit`，先跑它再跑 kit 的；已經是 kit 的不重裝；鉤子在 git 裡（追蹤的檔）的不動它，說一聲要自己加。訊息也可以多一行 `Action: K`（0.32.14 起；幾個用 `,` 或空白隔開，例如 `Action: 3, 5`，1 到 4 位數字、最多 10 個）：說這個 commit 做完卡 #N 的哪些行動；鉤子檢查那些行動在卡 #N 上、還沒 done，不對就擋下。CI 對這個 commit 送 `kit event ci <sha> ok`（全綠，帶不帶 `--task N` 都一樣，帶的話要跟 commit 的 `Task:` 同一張）時，kit 自動把那些行動標 done，`--proof` 是「CI <sha 前 7 碼> 全綠（commit 寫 Action: K）」，事件輸出多一行「任務 #N 行動 #K 做完了（commit 寫 Action: K，CI 綠）」；`--covers` 的舊 commit 各照自己的 `Task:`、`Action:`（repo 在放卡片那台才讀得到）；fail、queued 這些不動，行動不在或已經 done 就略過。卡在別台時，送事件那台讀到的 `Action:` 當成 `--action K,K` 跟 `--task` 一起帶過去（`--action` 只給 ci，只能是數字和 `,`）。`kit office report` 多一行「昨天的 commit 有對到任務卡：repo 有/全部、…」（`--json` 是 `commits: [{"repo", "task", "all"}]`；這台看得到的分支，merge 不算；一天算一次）。
- `metrics`（0.32.3 起）：量辦公室有沒有照卡的規矩做，一天一個數字。六個指標：
    - `commit`（commit 有寫 Task）：昨天的 commit（頻道 repo 裡這台看得到的分支，merge 不算，同一個 sha 只算一次）有一行 `Task: N` 的比例；沒做到的算在 commit 的 `Herdr:` 那格。
    - `send`（hc send 自己標卡）：昨天每一格用 hc 送話，自己在開頭寫了 `[#頻道 #N]` 的比例（kit 的鉤子幫忙補的、擋下的都算沒做到）。鉤子每則記一行在 `~/.config/agentkit/office-sends.tsv`。
    - `split`（接卡後有講分工）：昨天格子接的卡、開的卡，之後卡上有人說話（回覆、行動、開會、會議結論；自動開的分工會、沒人回自動收的、巡邏的不算）的比例。
    - `flow`（開著的卡沒卡住）：量的時候還沒做完的卡，不在 `patrol` 卡住清單裡的比例（是量的那一刻，記在昨天）。
    - `wait`（說在等的行動有 --wait）：還沒做完、文字有「等」或 wait 的行動，有 `--wait` 的比例；沒做到的算在行動的 `--agent`。
    - `ci`（CI 紅後卡上有討論）：昨天卡上記了 CI 紅（`事件：ci … 紅`，或開成卡的 `ci:` 那行），之後有人說話的比例。
- 什麼時候量：放卡片那台（沒有 `tasks=`、有卡）每天第一次跑 `kit office report`、`patrol`、`metrics` 時量昨天的，一個指標一行記進 `~/.config/agentkit/office-metrics.tsv`（日期、指標、做到、全部、百分比、沒做到的前五名）；已經有昨天的就不再量。不加排程。commit、send 每台各記一行（`commit@<機器>`、`send@<機器>`）：別台是 `office.conf` 頻道成員裡 `<機器>/<格子>` 的那幾台，用 `hc exec --on <機器> -- kit office metrics --raw` 拿（那台要 0.32.3 以上）；連不到記「沒量到」，不算 0，也不算進總數。
- 目標：預設 90%。來源的 `kit.yaml` 可以改（第一個有寫的來源）：

        targets:
          send: 80
          ci: 95

- 自動改善：`office.conf` 寫 `improve_task=<卡號>`（要的話 `improve_agent=<agent 或格子>`）。一個指標最近量到的 2 天都沒到目標：在那張卡加一個行動「hc send 自己標卡 只有 55%（目標 90%），主要是 t4×2、t2×1：補機制」（給 `improve_agent=`）；那個指標的行動還開著就不再加。最近 3 天都到目標（再前一天沒到，或只量了 3 天）：卡上記一行「達標：…」。沒寫 `improve_task=`：只看，不加行動。
- 拿不到來源就報：`office.conf` 寫 `miss_task=<卡號>`（要的話 `miss_agent=<agent 或格子>`）。Claude 格的 MCP 工具服務沒回、登入被拒、`…_source` 找不到、`tools.only` 沒開那支、書檔壞了打不開：同一格半小時內 3 次（沒開那支 2 次、檔壞了 1 次）、或兩格都碰到，就在那張卡加一個行動「拿不到來源：…」，同一件事一台一天一次（紀錄在 `~/.config/agentkit/source-miss.tsv`）。`miss_skip=<server>__<工具>,…`：角色本來就不該有的，不報。沒寫 `miss_task=`：不記也不報。
- 看：`kit office metrics` 每個指標一段：昨天的百分比、目標、沒做到的是誰，各台的，近 N 天的走勢（`--days`，1–365，預設 7）；連不到的機器最後一行寫「沒量到」。`--json`：`{"date", "metrics": [{"name", "label", "target", "yes", "all", "pct", "ok", "miss": [{"who", "n"}], "machines": [{"machine", "yes", "all", "pct"}], "trend": [{"date", "pct"}]}], "unmeasured": [機器], "goals": [...]}`，沒量到的值是 `null`（`goals` 見下一條）。`kit office report` 多一行「昨天的指標沒到目標：…」或「昨天的指標都到目標了」（`--json` 的 `metrics`，沒量過是 `null`）。
- 目標數字（0.32.14 起）：放卡片那台的 `office.conf` 寫 `goals=<機器>:<路徑>`（別台排程寫的 JSON，例如 `goals=home:.local/state/app-ci/goals.json`；機器是這台或沒寫就直接讀檔，路徑從家目錄算，不然 `hc file read --on <機器> <路徑>`），每個目標一行 `goal.<鍵>=<上限> <負責格> <名稱>`（例如 `goal.merge_to_live_median_min=30 home/t2 合併到上線中位數（分）`），要的話 `goals_channel=<頻道>`（預設 herdr）。`kit office patrol` 最多 5 分鐘讀一次（讀不到就略過），存在 `~/.config/agentkit/office-goals.tsv`：值大於上限、這個鍵沒有開著的卡，就開一張「目標超標：<名稱> <值>（上限 <上限>）」，`kit task goal` 給負責格（期限今天 23:59）；回到上限內（≤）連續 2 小時，kit 自己標那張卡做完（`--proof` 寫從幾點起、現在多少）。值是 `null` 或沒有這個鍵：沒量到，不算超也不算好。`kit office metrics` 最上面一段「目標數字（HH:MM 量）」每個目標一行（值、上限、到了／沒到、負責、卡號）；`--json` 的 `goals`：`[{"key", "label", "value", "max", "ok", "owner", "card", "at"}]`（`at` 是那份 JSON 的量測時間，Unix 毫秒；沒量到的是 `null`；沒設定是 `[]`）。
- `patrol`：還沒做完的任務裡，看起來卡住的，一件一行（新的任務在前）：`idle`：有人接（`doing`、`review`、`verify`）但 `--idle` 分鐘（預設 120）沒有任何一行（巡邏自己寫的不算）；還沒做完的行動全都在等事件（`--wait` 還沒到、也沒過預計時間，`ask:`、`on:` 不限時的也算）就不算（0.31.4 起）；`ask`：在這張上問你、還在等的（`asks`）最早那個已經等了 1 小時；`act`：行動等的（`--after`）都做完了、自己還沒做完，最後做完的那個已經過了 `--idle` 分鐘（有好幾個就列最早的）；`meet`（0.27.0 起）：開著的會議，開了 `--idle` 分鐘還有 agent 沒回（有好幾個就列最早開的）；`user`（0.31.9 起）：你在卡上說的話（上面「任務卡」）過了 10 分鐘還沒回（不看 `--idle`：你在等；`text` 是那句話，給人看的一行寫「站長問的話還沒回」）；`overdue`（0.31.0 起）：行動的 `--wait` 過了 eta 事件還沒到（每個都列，`since` 是該到的時間；給人看的一行寫「等 ci:… 過了預計時間（行動 #k）」）。`--json` 印 `{"stuck": [{"id": 7, "why": "idle", "since": 1763000000000, "text": "…"}], "unwired": [], "repeats": []}`（`since`：從什麼時候算起，Unix 毫秒；`text`：`idle` 是標題、`ask` 是問的話、`act`、`overdue` 是那個行動、`meet` 是會議題目；給人看的一行寫「會議等回覆」；`overdue` 多了 `k`（行動編號）、`wait`（「種類:鍵」）、`over`（過了幾分鐘）；每一項最後（1.41 起）多了 `nudged`（同一種巡邏連著問了幾次，中間卡上沒有別的一行）、`escalated`（`nudged` 到 2、不是 `ask`、`meet`：`--nudge` 會交給主管））。`unwired`（0.31.0 起）：有行動在等、但 `kit event` 從沒收過的事件種類（照字母排），也就是還沒有程式送那種事件，給人看的寫「還沒接上的事件：…」。巡邏也把時間到了的 `time:` 等記成到了、叫醒那一格（上面「等事件」），印「任務 #N 行動 #k 等的時間到了：叫醒 …」。`--idle` 只能是數字（不然 `usage`）。
- 頻道裡沒人回的問題（0.31.8 起）：`kit channel say` 說的一句（你問的，0.32.0 起 10 分鐘，不看 `--idle`），過了 `--idle` 分鐘還沒有 `reply`（`kit channel reply`，或 `kit task new --from-msg` 開成任務）就列（一則一行「#頻道 的問題 #編號 還沒回（…起，負責 X）：那句話」）。`--nudge`：用 hc 送給頻道的負責人「巡邏：#頻道 的問題還沒回：<那句話>（回：kit channel reply 頻道 編號 '…'）」，在頻道紀錄記一行 `nudge`（不算訊息，`--idle` 內不再送）；已經提醒過 2 次：改送主管「巡邏：#頻道 的問題 #編號 提醒 <負責人> 2 次都沒動（<那句話>），請改派或決定」。負責人沒有格子：照樣記一行（所以 2 次後會交給主管），說沒送到。`--json` 的一項：`{"id": null, "why": "channel", "since": …, "text": "那句話", "channel": "web", "msg": 5, "lead": "dev", "nudged": 0, "escalated": false}`（`id` 是 `null`：不是任務卡；`msg` 是訊息編號），排在任務的後面，照頻道名字、訊息編號排。
- 舊格已收掉、兩台都有同角色時，優先交給放卡機器上唯一在跑的同角色格。沒有唯一人選時沿用原機器的接替規則。仍在跑的格照指定地址，核准角色照核准名單。接手的格重新接卡時會放下以舊遠端地址為名的席位。
- 換格自動搬（#437）：放卡片那台的巡邏，看到卡上沒做完的行動、還開著的會、頻道的 `agents=` 寫的格已經不在了（hc 找不到，或別台的巡邏記成 gone）：同一個 agent 在別格跑（`kit open --agent` 開的新格），行動用 `kit task act N K --agent <新格>` 改派（新格會被叫醒）、卡上記一句、頻道成員換成新格，會議裡新格回的算舊格的；沒有新格接手就馬上報給主管一次（記在 `notes/stuck/cell-moved`），卡上也記一句。
- 連進來的機器叫另一個名字（#961）：機器自己加過來時用它 core 的名字（例如 `my-laptop-core`），卡上寫的是 `laptop`。放卡片那台的 `office.conf` 寫 `peer.my-laptop-core=laptop`，它叫的 kit 就認成 `laptop`（只有這台自己讀這一行，對方改不了）。
- 站長操作用的電腦（#961）：卡片放在別台、站長坐在這台看 Kit 面板時，放卡片那台和站長這台的 `office.conf` 都寫 `desk=<機器>[,<機器>…]`（例如 `desk=laptop`）。那台的 kit 找不到是哪一格叫的（連上層的程式都查過，也就是它的 Kit 面板或站長自己開的終端機），就照站長在這台面板上按的一樣做：答題、排頻道、看巡邏（`office patrol --json`）、清「等你」。它的格叫的還是只能用那一格的名字，經它轉送的別台不算；`--file`、`--page` 這些限制照舊，要指紋的題還是要指紋。沒寫：那台沒有格的呼叫照舊用使用者名稱寫卡。
- 只開放 `exec` 名單給別台時（core 的 `[peers.<機器>] allow = "send"`），`env` 要列全 kit 轉送會帶的：`KIT_TAB`、`KIT_AGENT`、`KIT_TAB_TASK`、`KIT_TASKS_HERE`、`KIT_SHOT_IN`、`KIT_REPO`（在 git repo 裡叫的）、`KIT_PROOF_WEAK`（證據要卡上附件才算）；發 CI 事件的那台加 `KIT_EVENT_CELLS`。少一個，帶到它的那次整個被擋（`machine.exec needs write`）。
- 只收 CI 那台的 CI 結果（#150）：放卡片那台的 `office.conf` 寫 `ci_from=<機器>[,<機器>…]`（例如 `ci_from=home`）：別台用 `hc exec` 叫的 `kit event ci`、`kit event deploy`，只有這幾台自己叫的會做（它會叫醒在等這個 CI 結果的格；`event ci` 綠時也照 `--task`、`--action`（commit 的 `Task:`、`Action:`）把那項標成做完），其他台的格、經這幾台轉送的別台（`relay.<機器>`）叫就擋。沒寫：照舊每台都收，但別台叫的綠不會標做完。
- 從別台的面板換用哪一家（#1504）：這台的 `office.conf` 寫 `use_from=<機器>[,<機器>…]`：那幾台的 Kit 面板能叫這台的 `kit tab use <分頁> claude|codex [--check | --model M]`。它的格叫的、經它轉送的、沒列的都擋；沒寫就每台都擋。
- 巡邏自己催（#150）：`office.conf` 寫 `patrol_nudge=<分鐘>`、這台放卡片（沒有 `tasks=`）：沒帶 `--nudge` 的巡邏（Kit 面板每幾分鐘跑的那個）每隔那麼多分鐘也照 `--nudge` 催一次，上次催的時間記在 `notes/tasks/.patrol-nudge`。沒寫或 `0`：照舊只看不催。Windows 的巡邏（kit.ps1）沒有這個。
- `--json`（0.31.2 起）：只印 JSON 那一行；叫醒、`--nudge` 平常會印的話都不印（stderr 也沒有，只剩警告），合併 stdout 和 stderr 讀也只有一行 JSON。
- 同一件事做了 3 次（0.32.8 起，1.55）：還沒做完的卡上，行動和人說的話（`act`、`reply`、`fyi`；「巡邏：」開頭的不算）把十六進位 7 位以上（sha）、數字、空白、標點拿掉後一樣、而且還剩 7 bytes 以上的，出現 3 次以上，巡邏就給接這張的人（第一個接的 agent，沒有 agent 就是那一格；沒人接就不指定）加一個行動「做成機制：<第一次那句，超過 80 bytes 切掉>」，再記一行 `notice`「巡邏：同一件事做了 K 次：… → 加了行動『做成機制』」，印「任務 #N 同一件事做了 K 次：…→ 加了行動『做成機制』」。卡上已經有同一句「做成機制：…」的行動就不再加（一張卡、一件事只加一次）。不用 `--nudge` 也會加。`--json` 多 `repeats`：這次加的 `[{"id": 7, "text": "…", "count": 3}]`（沒有是 `[]`）。手動重做同一步（例如一直重新核准同一個 PR）的事，就變成卡上要做的行動，`kit task stopcheck` 看得到。
- `unreachable`、`no_agent`（0.32.6 起）：還沒做完的行動，`--agent` 給的名字叫不到（kit 沒綁格子、hc 找不到），或那一格只剩 shell；`--nudge` 時問主管。被問的格子在卡上 `kit task say --kind reply`，等 `ask:<它>` 的行動就算回了（`answered`）。
- `goal_overdue`（0.32.7 起）：`kit task goal` 的目標卡過了期限還沒 done（`since` 是期限，`text` 是完成條件）；`--nudge` 時問主管「巡邏：目標卡過了期限還沒達成（負責 X），現在卡在哪？」，每段時間一次。
- `--nudge`：每一件用 `kit task say` 問接的格子（跟 `say` 一樣先記一行 `reply` 再送）`巡邏：<很久沒有動靜｜問的事還沒有回｜等的行動都做完了還沒開始>，現在卡在哪？`。`ask` 不問（0.27.1 起；它在等你，不是等接的格子），只列出來。`act`（0.29.0 起）只問那個行動是誰的：`kit task say --to <它的 --agent，沒給就是記它的那一格>`；`overdue`（0.31.0 起）一樣只問它是誰的（`巡邏：等 ci:… 過了預計時間（行動 #k），現在卡在哪？`），而且同一個等只問一次（重設 `--wait` 才算新的）；`user`（0.31.9 起）只問送給的那個人（`巡邏：站長問的話還沒回，現在卡在哪？`），10 分鐘內不再問，連著問了 2 次一樣交給主管。`meet` 不一樣：記一行 `notice`「巡邏：會議等回覆，現在卡在哪？」（補充是還沒回的 agent），再把會議的問題（跟 `kit task meet` 送的一樣）只送給還沒回的 agent。同一張、同一種在 `--idle` 分鐘內已經問過（任務裡有那句 `reply` 或 `notice`）就不再問；還是會列出來。交給主管（0.31.5 起）：同一張、同一種已經連著問了 2 次、中間任務上沒有別的一行（巡邏自己寫的不算），第 3 次不再問接的格子，改用 `kit task say --to <主管>`（`office.conf` 的 `boss=`）說 `巡邏：#N 提醒 <它是誰的，idle 寫「接的人」> 2 次都沒動（<為什麼>：<標題或行動>），請改派或決定`；交了之後一樣 `--idle` 分鐘內不再交，有人在卡上寫了一行就重新數。`ask`、`meet` 不交。
- 頻道（0.30.0 起）：頻道就是專案。`office.conf` 每個頻道兩行（0.31.8 起可以再一行 `channel.<頻道>.lead=<agent>`：誰負責回這個頻道的問題；沒寫就是 `agents=` 的第一個，沒有成員就是主管 `boss=`）：`channel.<頻道>.repos=web,api`（它管的 git repo，名字跟頻道的規則一樣）、`channel.<頻道>.agents=dev,box/t2`（成員：agent 名字、這台的格子或 `<機器>/<格子>`，跟 `kit task act --agent` 一樣）。一個 agent 可以在好幾個頻道；不在任何頻道也可以。一張任務只有一個頻道。有 `tasks=` 的機器，`kit channel …` 也在放卡片那台跑（頻道跟卡片放一起）。
- 主題歸哪個角色（#1151）：放任務卡那台的 `~/.config/agentkit/topics.tsv`，每行「字<tab>角色」。`kit task act … --agent`（新的、改派、定期）的文字有某個字，收的格是表上別的角色、文字裡又沒有它自己的字：`usage`，什麼都不記，說該派給哪個角色；加 `--why` 就照派，原因記在卡上。表上沒有的角色、不在格子裡跑的（腳本）不檢查；沒有這個檔就不檢查。
- 別的頻道的卡（#492）：格子在一張卡上給自己加行動（`kit task act N "…" --agent <自己>`），卡的頻道有成員（`channel.<頻道>.agents=`）卻沒有它，kit 提醒「任務 #N 是 #頻道 的事，你不在 #頻道…該由那個頻道的格做；真的要你接，先在卡上講定」，行動照記。不提醒：主管（`boss=`）、請人審的行動、那張卡上已經有別人派給它的行動（有人請它來：infra 裝 setup、security 審查、別的頻道請它幫忙都是這樣進卡的）。沒有按角色或頻道豁免的名單：沒人請就自己接別的頻道的事，誰都提醒，各頻道自己的審查也一樣。
  - `kit channel list [--agent a] [--json]`：每個頻道一行（照名字排）：它管的 repo、成員、各狀態幾張任務（做完的也算）；只在任務上出現、`office.conf` 沒寫的頻道也列（「還沒設定」）。`--agent`：只列它是成員的頻道。每行有「負責：X」（0.31.8 起）。`--json` 印 `{"channels": [{"name": "web", "repos": ["web", "api"], "agents": ["dev", "box/t2"], "configured": true, "tasks": {"new": 1, "doing": 2, "review": 0, "verify": 0, "done": 3}, "lead": "dev"}]}`（`configured`：`office.conf` 有寫；`lead`（1.44 起）：負責的，算法同上）。
  - `kit channel set <頻道> [--repo r]... [--agent a]... [--lead a]`：設定一個頻道，給了 `--repo` 就把 repo 整個換掉、給了 `--agent` 就把成員整個換掉，沒給的那樣保留（0.32.57 起；之前沒給就清成空的）；負責人只有給 `--lead` 才換（只給 `--lead`：repo、成員都不動，0.31.8 起）。`kit channel join|leave <頻道> --agent a...`：加入、離開（已經在、本來就不在：照樣成功）；離開沒設定的頻道：`not_found`。只改那個頻道的兩行，其他行照原樣（換到最後面）。`--json` 印那個頻道（跟 `list --json` 的一項一樣）。名字不對：`usage`。
  - `kit channel set <舊頻道> --to <頻道>`：舊頻道併進另一個：之後寫舊名字的都算新的，列表不再列它（先把沒做完的任務搬過去；`--to -` 取消）
  - 在頻道講話（0.31.8 起）：每個頻道一份紀錄 `~/.config/agentkit/notes/channels/<頻道>.tsv`（跟任務卡一樣只往後加；有 `tasks=` 的機器在放卡片那台）。訊息照順序編號 1、2、3…。
    - `kit channel say <頻道> "一句話" [--file 路徑]... [--for 格子] [--json]`：記下這句（誰說的：跟 `kit task say` 一樣是這一格的 agent、格子；在 Herdr 的辦公室打的：兩個都空，算你），再用 hc 送給負責人的格子「[#頻道] <誰> 問：<那句話>（回：kit channel reply 頻道 編號 '…'）」（誰：agent，沒有就格子，都沒有是「使用者」）。不送給自己。負責人沒有格子：照樣記，`sent` 是 `false`，警告一句。`--file`（可以好幾個）：成員（`agents=`）和負責人每人用 `hc put <格子> <檔>` 收到檔（跳過自己；沒有格子、`hc put` 失敗只警告），送出的那句多「（附檔：<那一格收到的路徑>、…）」；紀錄存原來的完整路徑。檔不在：`not_found`。`--json` 印 `{"channel": "web", "id": 3, "lead": "dev", "sent": true}`（`sent`：負責人那格收下了）。
    - `kit channel reply <頻道> <訊息編號> "回答" [--json]`：記一則回答，連到那則；問的是 agent 的格子就用 hc 告訴它「[#頻道] <誰> 回你的 #編號：<回答>」（你問的：不送，辦公室畫面看得到）。沒有那則：`not_found`。`--json` 印 `{"channel": "web", "id": 4, "reply_to": 3, "tab": "t3", "sent": true}`（`tab`：告訴了哪格，沒送是 `null`）。
    - `kit channel show <頻道> [--limit 則數] [--json]`：最後幾則（預設 50），最新的在最後，第一行是「#頻道　負責：X」，沒回的問題標「還沒回」，有檔標「（附檔：檔名、…）」。`--json` 印 `{"channel": "web", "lead": "dev", "messages": [{"id": 1, "from": "dev", "at": 1763000000000, "text": "…", "reply_to": null, "answered": true, "files": [{"name": "稿.html", "path": "/home/me/稿.html"}]}]}`（`from`：agent，沒有就格子，你說的是 `null`；`reply_to`：回答的是哪則，不是回答是 `null`；`answered`：有人回了它；`files`：`--file` 的檔，沒有是 `[]`）。
    - 送到了沒（0.32.0 起）：送給負責人的結果記成一行 `deliver`（agent、格子是送給誰，文字是 `sent`：它閒著，馬上打進去；`queued`：它在忙，這一輪結束就打進去；`failed`：沒有格子、格子關了、hc 沒收；補充是訊息編號；不算訊息）。你問的（在 Herdr 的辦公室打的）負責人沒收到：當下就改送主管（`boss=`）「[#頻道] 站長問：<那句話>（負責的 X 沒收到，請你回或轉給人；回：kit channel reply 頻道 編號 '…'）」，再記一行 `deliver`，不等巡邏。印「…，送到了（t7，對方在忙，排隊中）」「…，沒送到，改送主管 boss（t3）」。`say --json` 最後多 `delivered`：`{"to": "dev", "tab": "t7", "state": "queued"}`；`show --json` 每則最後多 `delivered`（沒送過是 `null`，那則被回了 `state` 是 `answered`）。
    - 代轉（0.32.0 起）：agent 替別格轉話（例如站長在某一格說的）加 `--for <格子>`（格子、`機器/格子` 或 agent 名稱）：`from` 照舊是說的這個 agent（或格子），另記原說話的格；送給負責人的那句寫「<誰>（代 <格子>）問：…」，`show` 寫「#3 dev（代 t9）」。`show --json` 每則最後多 `for`（不是代轉是 `null`），所以 `from` 是 `null` 才是站長本人。
    - `lead_tab`（0.32.0 起）：`kit channel list --json`（也就是 `kit status --json` 的 `channels`）每個頻道、`kit channel show --json` 最上層，在 `lead` 後多 `lead_tab`：kit 自己對出來的負責人格子（`lead` 是 agent 名稱就找綁它的格子，本身是格子就是它），對不到是 `null`；畫面不用自己對。
    - `ended`（0.32.54 起）：同一個地方在 `agents` 後多 `ended`（有才寫；沒有就沒這個欄位）：成員裡已經不在 hc 跑著的格（這台或連得上的別台；hc 沒回就是空的），畫面標成已結束、別當成有人在顧這個頻道；文字版在成員後面寫「（已結束）」。
    - 負責人不會做完一輪卻沒回你：你問的、送給這一格（或它的 agent）、還沒回的，`kit task stopcheck` 列出來「頻道 #qt 站長問的還沒回（訊息 #3）：…（回：kit channel reply qt 3 '…'）」（JSON `{"id": null, "kind": "chan", "channel": "qt", "msg": 3, "text": "…"}`），Stop hook 擋住它結束，直到它 `kit channel reply`。
    - 沒人回：`kit office patrol` 會追（見上面 `patrol`；你問的 10 分鐘，agent 問的 `--idle`），只是最後的保險。
    - 問題要變成工作：負責人跑 `kit task new "標題" --channel <頻道> --from-msg <訊息編號>`：新卡第一行引用那則（「<那句話>」（#頻道 的訊息 #編號，<誰> 說的）），頻道紀錄多一則回答「開成任務 #N」（算回了，巡邏不再追；問的人是 agent 也會被告訴）。`--from-msg` 要跟 `--channel` 一起給；沒有那則：`not_found`，什麼都沒寫。

## 中文說明：`kit describe`

skill 的說明常常是英文。中文說明只給面板看，agent 還是讀原本的說明：說明是 agent 判斷什麼時候叫這個 skill 用的，每次開對話都會讀，改成中文不會省 token，還可能讓它比較不會被叫到。

    kit describe --todo                         # 還沒有中文說明的（一行一個：種類:名字 TAB 原本的說明；本來就是中文的不列）
    kit describe skill brainstorming "<中文>"   # 寫一個；再寫一次就換掉

寫在那個項目所在來源的 `descriptions-zh.txt`（一行一個：`種類:名字 TAB 原本說明的雜湊 TAB 中文`），跟著 `kit push` 送出、簽章，別台不用再翻。翻譯只做一次：原作者改了說明（例如收新版），那一行就不算數，面板改回顯示原文，`kit describe --todo` 又會列出它。kit 自己不叫模型：請一個 agent 跑 `--todo`，翻好一個一個寫回去。

## 公司的不動，其他只能透過 kit

skill、MCP、外掛只有兩種會被 Claude Code、Codex、omp 載入：**kit 放的**，和**公司的**。其他的（agent 自己 `npx` 裝的、手動複製的、從 marketplace 裝的外掛）每次 `kit sync`（包括開工具時自動跑的那次）都會讓工具不載入。沒有開關，每台用 kit 的電腦都一樣。

- **公司的**（kit 不收、不擋、不改）：
  - 工具原廠的：Claude 同步下來的 skill 裡 `manifest.json` 的 `source` 是 `anthropic…` 的、Claude 內建的、claude.ai 的 connector；Codex 的 `~/.codex/skills/.system`；omp 自己的。
  - 公司管理員放的：要 root（Windows：系統管理員）才能改的資料夾（Claude `/Library/Application Support/ClaudeCode/`、`/etc/claude-code/`、Windows `C:\Program Files\ClaudeCode\`；Codex `/etc/codex/`、Windows `%ProgramData%\OpenAI\Codex\`）；Claude 同步的 skill 裡，帳號的組織是 Team 或 Enterprise 的。
  - 專案 commit 進 git 的：專案裡 `git ls-files` 有列的 `.claude/skills`、`.agents/skills`、`.codex/skills`、`.omp/skills`、`.mcp.json`、`.codex/config.toml`、`.omp/mcp.json`。
  - 從 marketplace 裝的外掛**不算**公司的（就算是官方 marketplace）。
- **怎麼擋**：只改各工具「載入什麼」的設定，檔案不刪也不搬：

  | 工具 | skill | MCP | 外掛 |
  |---|---|---|---|
  | Claude Code | `~/.claude/settings.json` 的 `skillOverrides: {"<名字>": "off"}`；專案裡的寫進那個專案的 `.claude/settings.local.json` | 帳號的：`settings.json` 的 `deniedMcpServers: [{"serverName": "<名字>"}]`（`~/.claude.json` 不動）；專案 `.mcp.json` 的：`.claude/settings.local.json` 的 `disabledMcpjsonServers` | `enabledPlugins: {"<外掛>": false}` |
  | Codex | `~/.codex/config.toml` kit 那段裡的 `[[skills.config]] name = "<名字>" enabled = false` | 那個 `[mcp_servers.<名字>]` 裡 `enabled = false` | `[plugins."<外掛>"]` 裡 `enabled = false` |
  | omp | `~/.omp/agent/config.yml` 的 `disabledExtensions: [skill:<名字>]` | `~/.omp/agent/mcp.json` 的 `disabledServers` | `omp plugin disable --scope user <外掛>` |

  各工具都是照名字關，所以跟 kit 的或公司的同名的不擋（不然會連它們一起關掉）。
- **你自己寫的設定不會不見**：kit 把它寫的每一項、和那裡原本的值記在 `~/.config/agentkit/blocked.tsv`；東西收進 kit、變成公司的、或 `kit uninstall` 時，把那一項拿掉、原本的值放回去。agent 把關掉的設定改回來，下一次 `kit sync` 再關掉。
- **看哪些資料夾**：整個帳號，加上開工具時所在的專案（`kit sync --hook`；在 git 裡就是整個 repo），和 kit 已經知道的資料夾（`kit add --dir`）。不掃整台電腦。
- **擋了什麼**：擋下新的東西時 `kit sync` 會列出來；全部列在 `kit list --json` 的 `blocked`（Kit 面板也會列）。
- **要用被擋下的**：收進 kit，再加：有原本網址的用 `kit collect <網址>`，沒有的用 `kit new skill <名字> --from <資料夾>`（在來源的說明寫它從哪裡來），然後 `kit add skill <名字>`。kit 要放的地方已經有一個不是 kit 放的同名資料夾時（例如 `~/.claude/skills/<名字>`），kit 先把它備份到 `~/.config/agentkit/backups/skills/`，再換成 kit 的（跟 `kit sync --force` 一樣）；git 有記錄的（專案 commit 的）不換。

## 外掛（plugin）

外掛是一包一起用的東西：skill、hook（agent 開始、送出訊息時自動跑的程式）、MCP、指令。它是來源裡的 `plugins/<名字>/`，裡面有 `.claude-plugin/plugin.json`（可能還有 `.codex-plugin/plugin.json`，和 `package.json` 的 `pi` 或 `omp` 寫 omp 的擴充）。

    kit collect <原作者 repo 網址> [--skip 不要的檔案或資料夾]...   收進來（只收各家會讀的部分）
    kit add plugin <名字>                                             整個帳號都用
    kit rm  plugin <名字>
    kit add --dir <資料夾> plugin <名字>                              只有這個資料夾（Claude、omp；Codex 不行）
    kit rm  --dir <資料夾> plugin <名字>

- **跟原作者的裝法一樣**：kit 照 Claude、Codex、omp 自己裝外掛的方式裝（`claude plugin install`、`codex plugin add`、`omp plugin install`），所以每次自動開、記等級、子 agent 套用這些都跟原版一樣。
- **不從原作者那邊裝、不自動更新**：kit 在這台做一個自己的外掛清單（`~/.config/agentkit/plugins`，名字叫 `kit`），放來源裡的那份（用核准紀錄的話就是簽過的版本）。來源換版本，`kit sync` 才重裝。
- **收的時候只收用得到的**：manifest、`skills/`、`commands/`、`agents/`、`hooks/`、`.mcp.json`、`package.json` 和它寫的擴充資料夾、LICENSE；不收說明文件、圖片、範例、`.github`。`--skip` 再拿掉不要的（例如資訊列），`plugin.json` 裡指到它的 hook 也一起拿掉；`third_party.lock` 記住，`kit collect <名字>` 再收時照樣不收。會跑的程式都會列出來，送出前請看過。
- **Codex 的 hook 要信任**：kit 自己在 `~/.codex/hooks.json` 的 hook（`kit sync --hook`、`kit handoff-hook`、`kit codex-guard`），kit 寫進新的或改過的時先問 Codex 信任了沒有，還沒才用 `kit pending` 提醒你打 `/hooks`，已經信任（例如你或別的 agent 打過）就不提。Codex 第一次看到外掛的 hook（每個版本一次）要你在 Codex 打 `/hooks` 信任。用核准紀錄的電腦（`kit init … --approvals`），和簽章的那台（打過 `kit approve`，用它記住的核准紀錄和金鑰驗）上，kit 只對**簽過的版本**、而且 Codex 那份跟 kit 那份一模一樣時，自己請 Codex 信任（hash 是 Codex 自己算、自己寫進 `~/.codex/config.toml`，寫完再問 Codex 一次確認）。其他情況 kit 不碰，用 `kit pending` 提醒你打 `/hooks`。先裝、後簽也可以：簽好後下一次 `kit sync` 就請 Codex 信任。
- hook 要 node（或 python）的話，`kit list --json` 的 `needs` 會列出來，畫面程式提醒這台要裝。
- 外掛和 skill 不能同名。已經單獨加了外掛裡的 skill，先 `kit rm skill …`，不然會有兩份。
- **只加到一個資料夾**（`kit add --dir`）：用 Claude 和 omp 自己的資料夾範圍裝，kit 在那個資料夾跑它們的指令；kit 不改 git 有記錄的檔案。`kit rm --dir` 只拿掉 kit 在那裡裝的，`kit sync` 照常（來源換版本就重裝），`kit uninstall` 也會拿掉。
  - Claude：`claude plugin install <外掛>@kit --scope local`。Claude 寫在它的「專案」的 `.claude/settings.local.json`（`enabledPlugins`），裝了什麼記在 `~/.claude/plugins/installed_plugins.json`（`"scope": "local"`、`projectPath`）。Claude 的專案是 git repo 的最上層：資料夾在 repo 裡面時，**整個 repo** 開的 Claude 都有（kit 會說）；不在 git 裡就是那個資料夾本身（它的子資料夾開的 Claude 沒有）。`settings.local.json` git 不記（Claude 自己把它寫進 `~/.config/git/ignore`）；這個檔案 git 有記錄的話 kit 不裝 Claude 的。
  - omp：`omp plugin install <外掛>@kit --scope project`。omp 寫在它的專案的 `.omp/plugins/`（`installed_plugins.json`、`omp-plugins.lock.json`、`node_modules/<外掛>` 指到 omp 的快取）；omp 的專案是往上第一個有 `.omp/` 的資料夾（沒有就是 git repo 的最上層），所以 kit 先在那個資料夾建 `.omp/`，只有那裡和子資料夾開的 omp 有。這些是新檔案，git 沒記錄（`git status` 會看到）；`.omp/plugins` git 有記錄的話 kit 不裝 omp 的。
  - Codex：**Codex 只能整個帳號裝**（沒有資料夾的範圍；kit 也不把外掛拆成 skill，會少了 hook 和 MCP）。在那個資料夾開的 Codex 沒有這個外掛，kit 會說；要 Codex 也有就 `kit add plugin <名字>`。
  - 「只透過 kit」：kit 在資料夾裝的外掛算 kit 的，不會被擋。

## 給程式讀的介面

kit 本身只有指令。想用按的（例如在終端機程式裡加一個 kit 面板），那個程式跑下面這些指令。**這一節是唯一的清單**：沒列在這裡的輸出（給人看的字）隨時會改，程式不要去解析。
kit 不附任何畫面程式，那些程式的裝法看它們自己的說明。

### 版本：`kit api`

    kit api        →  1.22

印一行 `major.minor`。major 加一＝不相容的改變（欄位拿掉或改意思、錯誤 code 改意思）；minor 加一＝新增欄位或指令（舊程式照樣讀得懂）。
畫面程式先跑它：major 不是自己認得的（或指令不存在＝很舊的 kit），就請使用者更新 kit 或畫面程式。這一節寫的就是 1.60（1.1：1.0 加上 `kit files`，要用它的程式先確認 minor 至少是 1；1.2：`kit files` 加上 `turns`，要用它的程式先確認 minor 至少是 2；1.3：`kit new mcp --config … --look`、`kit place … --json`、`kit list --json` 的 mcp 多了 `type`、`vars`、`needs`、`packages`，`here.folder` 多了 `agent`，要用的程式先確認 minor 至少是 3；1.4：`kit note`，要用它的程式先確認 minor 至少是 4；1.5：`kit note` 的 JSON 多了 `session`，`pid` 可能是 `null`；1.6：`kit status --json` 多了 `pending`，`kit pending`；1.7：`kit usage`，`kit context` 撞到用量上限時多了 `limit`；1.8：`kit list --json` 的 `sign`、`kit pending` 的 `up`、`kit add|rm skill` 一次多個、`kit outdated --json`；1.9：`kit list --json` 的 `kind` 多了 `plugin`、多了 `description_zh`，`kit describe`；1.10：`kit used`；1.11：`kit list --json` 的外掛多了 `parts`；1.12：`kit list --json` 多了 `blocked`；1.13：`kit add|rm --dir … plugin`，`kit list --json --dir` 的 `here.folder.plugins`；1.14：`kit list --json` 每一項的 `version`、`upstream`、`installed`、`held`，`--pid` 時的 `loaded` 和 `--tool`，`kit collect --dates`；1.15：Claude 的 MCP 改放在 kit 的外掛 `kit-mcp`，改了打 `/reload-plugins` 就生效，不用重開；`kit list --json` 多了 `claude_mcp`；1.16：`kit outdated --diff`；1.17：`kit hold`、`kit sync --only`，`kit list --json` 的 `held` 是 `true`（固定了）或 `null`；1.18：自動的同步不換已經在用的，`kit sync --only` 四種都可以，Claude 的規則的 `installed` 是 kit 存的那份；1.19：`kit add|rm|sync` 告訴開著的 agent，`--json` 印出告訴了誰，`--no-tell`；1.20：`kit list --json` 的 `sources[].dirty_since`，有改動 30 分鐘還沒送出時在 Herdr 提醒；1.21：`kit agents --open --json`；1.22：`kit open`、`kit add|rm --tab`、`kit tab list|show --json`；1.23：`kit place` 拿掉了，`here.folder.agent` 一律是 `null`；1.24：agent 檔的 `plugins:`，`kit agents --json` 的 `available.plugin`、每個 agent 的 `plugins`，`here.agent` 的 `plugins`，`kit agent … add|rm plugin`；1.25：`kit tab bind`，`kit tab list|show --json` 的 `role`，`kit note --json` 和 `--history` 的 `tab`、`role`，`kit note --history --role`，`kit status --json` 的 owner 項目多了 `tab`、`role`；1.26：`role` 併回 agent：`kit note`、`kit status --json` 裡的 `role` 改叫 `agent`，`kit note --history --role` 改成 `--agent`，`kit tab list|show --json` 拿掉 `role`（`agent` 本來就有），`kit tab bind` 寫的是 `agent`；`kit agent <名字> delete`；1.27：`kit pending add --choice`、`kit status --json` 的 owner 項目多了 `choices`，`kit pending answer`；1.28：`kit task`，`kit status --json` 多了 `tasks`；1.29：`kit note --task`、`kit pending add --task`，`kit note --json` 最後多了 `task`，`kit status --json` 的 owner 項目最後多了 `task`，任務卡多了 `asks`，任務的 `thread` 多了 `note`、`ask`、`answer`；1.30：`kit task act`，任務卡多了 `acts`，任務的 `thread` 多了 `act`、`actdone`；1.31：`kit office`，`kit status --json` 在 `tasks` 後面多了 `office`；1.32：`kit task meet`，任務卡在 `acts` 後面多了 `meets`，任務的 `thread` 多了 `meet`、`meetend`，`kit office patrol` 的 `why` 多了 `meet`；1.33：`kit task stopcheck`；1.34：`kit pending add --sign`、`kit pending answer --sig --at --host`，`kit status --json` 的 owner 項目最後多了 `sign`，`kit decisions verify`；1.35：`kit pending sign-message`；1.36：office.conf 的 `tasks=`、`machine=`（`kit task`、`kit office say` 在放卡片那台跑），`--agent`、`--to` 可以是格子或 `<機器>/<格子>`；1.37：`kit channel`，office.conf 的 `channel.<頻道>.repos=`、`.agents=`，任務的頻道照 `repos=` 對；1.38：`kit task act --wait`、`--eta`，`kit event`，任務卡的行動最後多了 `wait`，任務的 `thread` 多了 `wait`、`met`，`kit office patrol` 的 `why` 多了 `overdue`、JSON 最後多了 `unwired`，`kit task stopcheck` 不列還在等事件的行動，`kit status --json` 在 `office` 後面多了 `channels`；1.39：`kit event --task`、`--channel`，`kit event --json` 最後多了 `posted`，`kit status --json` 的 `self.commit` 是裝的那個 commit；1.40：任務卡行動的 `wait` 最後多了 `progress`，`kit event ci … queued|running|merged`（進度），`--wait on:<名字>`、`kit event on`；1.41：`kit office patrol --json` 每一項最後多了 `nudged`、`escalated`；1.42：`kit event --json` 最後多了 `opened`，沒人等的 `fail` 有 `--channel` 時開卡給主管；1.43：`kit task set … why|bounds`，`kit task show --json` 在 `verify` 後面多了 `why`、`bounds`；1.44：`kit channel say|reply|show`、`kit channel set --lead`、`kit task new --from-msg`，`kit channel list --json` 和 `kit status --json` 的 `channels` 每項最後多了 `lead`，`kit office patrol --json` 的 `why` 多了 `channel`（那項 `id` 是 `null`，多了 `channel`、`msg`、`lead`）；1.45：你在任務卡上說的話送給接的人，任務卡在 `meets` 後面多了 `asking`，`thread` 裡你說的話多了 `answered`，`kit task say --json` 最後多了 `asked`，`kit office patrol` 的 `why` 多了 `user`，`kit task --on <機器>`；1.46：`kit pending add --fyi`、`kit pending undo`、`kit pending answer|undo --from`、`kit pending --json`，`kit status --json` 最後多了 `answered`，`kit pending answer --json` 最後多了 `undo`、`from`、`host`、`tab`，`kit status --json` 的 owner 項目最後多了 `fyi`，`kit pending answer --json` 最後多了 `undo`；`kit office report`、`kit office say --tab`（`--json` 最後多了 `from`）；`kit task set … sent|reviewed|live`，任務卡在 `asking` 後面多了 `shas`；`kit channel say --json` 和 `show --json` 每則最後多了 `delivered`，`kit task stopcheck` 的 `kind` 多了 `user`、`chan`；`kit task meet --step|--option|--recommend`，會議在 `replies` 後面多了 `step`、`members`、`options`、`conclusion`，任務的 `thread` 多了 `from`、`meetstep`、`meetopt`、`meetrec`；`kit note --page`；1.47：`kit task set … live --machine|--from|--read`、`--file`，`shas.live` 從一個 sha 改成每台一筆的陣列（`machine`、`kind`、`sha`、`tree`、`from`、`how`、`same`），`shas` 多了 `sent_tree`、`sent_kind`、`sent_how`、`reviewed_tree`、`reviewed_kind`、`reviewed_how`，`ok`／`same` 改比 tree；1.48：`kit status --json --fields`、`kit list --json --fields`（`summary`、頂層區塊、`items.<欄位>`）、`kit list --json` 有快取；1.49：`kit task check-commit`、`kit sync` 裝的 commit-msg 鉤子，`kit office report --json` 的 `commits`，`kit status --json` 的 `relaunch`，`office.conf` 的 `relaunch=`；1.50：`kit task mine`、`kit task sendcheck`，Stop hook 看這一輪的 commit；1.51：`kit task take` 自動開分工會議，`kit task stopcheck --json` 的 `left` 多了 `split`、`splitq`，`kit office report --json` 的 `split`；1.52：`kit office metrics`，`kit office report --json` 的 `metrics`；1.53：`kit compact`，`kit status --json` 的 `compact`；1.54：`kit tab resume`；1.55：`kit pending add --say --in --blocking`，`pending` 每一筆的 `say`、`in`、`blocking`，`kit office patrol --json` 的 `repeats`；1.56：`kit task act N K done`、`kit task done` 一定要 `--proof`，`kit task goal`，`kit task show --json` 的 `goal_card`、`proof`（每個行動也有 `proof`），`kit task stopcheck --json` 的 `left` 多了 `goal`，`kit office patrol` 多了 `goal_overdue`；1.57：`kit pending add --default 選項 [--after 24h]`，`kit status --json`／`kit pending --json` 的 pending 多了 `default`、`auto_at`（Unix 毫秒，沒有是 `null`），時間到 `kit office patrol` 和 `kit task stopcheck --hook` 照預設答，`kit pending answer` 的 `--from` 多了 `auto`；1.58：任務卡的 JSON（`kit task show/list --json`、`kit status --json` 的 `tasks`）每個行動多了 `now`，卡多了 `stuck`，見「任務卡」；1.59：`kit office metrics --json` 最後多了 `goals`；1.60：`kit office mine`，見「辦公室」；`kit office report --json` 多了 `dropped`（昨天收掉沒做的行動）；任務卡多了 `said`；1.62：`kit push --status`、`kit push --auto`；1.63：`kit pending add --then`，pending 每筆最後多 `then`，Herdr 通知 `notice.kit-ask`；1.64：`kit task say --json` 最後多了 `auto_act`（#257）；1.65：任務卡的 JSON 最後多了 `for_you`、`for_you_why`，`kit task new`、`kit office say` 多了 `--by-owner`（#259）；1.66：`kit task act N K done`、`kit task say` 的 `--shot`，`kit task shot`，`kit task show --json` 最後多了 `shots`（#234），`--wait ci:<sha>@next`（#261）；1.67：`kit status --json` 的 `--lite`、`--since-hash`（回 `same`、`hash`）、`--with patrol,mine`，`kit task list --state`、`--since`，`kit task say --to` 可以給好幾個（#152）；1.68：`kit pending --json` 和 `kit status --json` 的 pending 每筆最後多了 `task_title`、`task_channel`（那張卡的卡名、頻道，沒有卡是 `null`，#283）、`no_task`（`kit pending add --no-task` 的原因，沒有是 `null`）；`kit pending add` 沒有卡（沒給 `--task`、這格也沒接卡）又沒給 `--no-task "為什麼"`：`usage`）；1.69：任務卡的 `level`（`緊急`、`優先`、`一般`、`不急`；`kit task list --json`、`kit task show --json`，`kit status --json` 沒有），`kit task new --level`、`kit task set N level`，清單、stopcheck、巡邏照等級排（#355）；`--wait ci:next@<repo>`、`kit event … --repo`（#152）。
`kit status --json`（1.3 起）：要用它的程式先確認 minor 至少是 3。

### 共同規則

- 下面的 JSON 指令：stdout **只有** JSON；給人看的字（進度、警告、kit check 的問題）都在 stderr，可以照原樣顯示給人看。
- 成功：exit 0。失敗：exit 不是 0，stdout 一行

      {"error": {"code": "not_init", "message": "還沒設定：先打  kit init <網址或資料夾>"}}

  `message` 是給人看的（跟 stderr 上的一樣），程式只看 `code`：

  | code | 意思 |
  |---|---|
  | `usage` | 參數不對 |
  | `not_init` | 還沒 `kit init` |
  | `busy` | 另一個 kit 正在跑（等一下再試） |
  | `no_source` | `--to` 找不到那個來源或資料夾 |
  | `not_git` | 來源不是 git repo |
  | `check_failed` | `kit check` 有問題（細節在 stderr），什麼都沒送 |
  | `no_git_identity` | git 還沒設名字和信箱 |
  | `author_not_allowed` | git 信箱不是 `author_domains` 的網域 |
  | `bad_push_mode` | `kit.yaml` 的 `push` 不是 `pr` 或 `direct` |
  | `no_origin` | `push: pr` 的來源沒有 origin |
  | `no_remote` | `push: direct` 的來源沒有 remote |
  | `not_on_branch` | `push: direct`：現在不在分支上 |
  | `out_of_sync` | `push: direct`：本機和 remote 不一致：有沒推的 commit、remote 沒有這個分支、幾個 remote 不一樣新，或 remote 的新 commit 也改了你改過的檔（只是落後會自己接上再送） |
  | `host_not_allowed` | 主機不在 `allowed_hosts` |
  | `push_failed` | commit 或 push 失敗（`push: direct` 時 commit 可能已經在本機） |
  | `not_maintainer` | `collect` 只有維護者能用 |
  | `not_allowed` | `collect`：作者不在 `collect_sources` |
  | `download_failed` | `collect`：下載失敗 |
  | `no_skill` | `collect`：找不到 `SKILL.md` |
  | `bad_config` | `new mcp --config`：看不懂貼上的設定（或有 kit 不收的東西，`message` 說是什麼） |
  | `several_servers` | `new mcp --config`：設定裡有好幾個 server，要寫名字；錯誤裡多一個 `"servers": ["名字", …]` |
  | `not_found` | `new mcp --config`：寫的名字不在設定裡；一樣有 `"servers"` |
  | `no_name` | `new mcp --config`：設定裡沒有名字（只有一個 `{...}`），要寫名字 |
  | `bad_name` | `new mcp --config`：名字只能用小寫英文、數字和 `-` |
  | `exists` | `new mcp --config`（不加 `--look`）：已經有這個名字的 mcp |
  | `no_agent` | `open`：來源裡沒有這個 agent |
  | `no_session` | `tab resume`：kit 沒記到那一格的 Claude 對話，或那一格不是 Claude |
  | `live` | `tab resume`：那一格的 agent 還在跑 |
  | `error` | 其他 |

  之後可能加新的 code（minor 加一）：不認得的 code 當作 `error`。
- 字串照 JSON 規則跳脫；路徑是這台電腦的寫法。欄位順序固定，但程式應該照名字讀。
- 來源資料夾（`dir`）是解開捷徑後的實際路徑（Mac 的 `/tmp/x` 會是 `/private/tmp/x`；Windows 也解開 junction 和 subst 的磁碟機）。程式拿自己的路徑來比時，先一樣解開。

### `kit list --json [--dir 資料夾] [--pid 程式編號 [--tool claude|codex|omp]]`

    {
      "kit": "0.4.0",
      "sources": [
        {"name": "team", "source": "<網址或資料夾>", "dir": "<clone 的資料夾>", "push": "pr", "changed": ["rules/a.md", "skills/b/SKILL.md"], "dirty_since": 1795690000000}],
      "tools": ["claude", "codex", "omp"],
      "items": [
        {"kind": "skill", "name": "b", "status": "used", "new": false, "changed": true, "source": "team", "description": "…", "path": "<檔案>",
         "needs": [{"tool": "node", "title": "Node.js", "min": "18", "have": "", "ok": false, "install": "<要跑的指令>"}],
         "packages": [{"kind": "npm", "ok": false, "had": false, "install": "<要跑的指令>", "bad": ""}]}],
      "kit_version_wanted": ""
    }

- `sources[].push`：`pr`（送出要開 PR）或 `direct`（直接推）。`sources[].changed`：`kit push --to <name>` 會送的檔案（相對來源資料夾，`/` 分隔；改過的 rule、skill、mcp、agent、外掛、`third_party.lock`、`descriptions-zh.txt`，加上只改了 `collect_sources` 的 `kit.yaml`）；沒有就是 `[]`，不是 git repo 也是 `[]`。`sources[].dirty_since`（1.20 起）：`changed` 不是 `[]` 時，kit 第一次看到它有東西要送的時間（1970 起的毫秒，記在 `~/.config/agentkit/unsent.tsv`，下次照樣是同一個值）；送完（`changed` 變回 `[]`）是 `null`，kit 也忘掉它。同一次 `kit list --json` 也提醒：有改動 30 分鐘還沒送出、2 小時內沒提醒過，就在 Herdr 寫一份提醒（`hc doc set notice/kit-unsent`：`{"id": "<來源>:<dirty_since>", "title": "Kit 來源還沒送出", "body": "<來源> 有改動 N 分鐘還沒送出：其他機器拿不到（kit push --to <來源>）"}`）；這台的 hc 沒有 `doc`（舊的 Herdr core）或沒有 hc 就不提醒，下次再試。
- `claude_mcp`（1.15 起）：一定有。這個帳號的 Claude 怎麼拿到 kit 的 MCP：`"plugin"`（kit 的外掛 `kit-mcp`：改了打 `/reload-plugins` 就生效）或 `"config"`（寫在 `~/.claude.json`：沒裝 Claude、Claude 太舊、或裝外掛失敗；改了要重開 Claude）。畫面程式照它選 reload 還是重開。Windows 的 kit 還沒做 `kit-mcp`，一律是 `"config"`。
- `items[].kind`：`rule`、`skill`、`mcp`、`agent`、`plugin`（1.9 起）。`description`：skill、agent 是 frontmatter 的、mcp 是 yaml 的 `description:`、外掛是 `plugin.json` 的、規則是檔案第一行 `# ` 標題（1.9 起）。`description_zh`（1.9 起）：有人用 `kit describe` 寫了這個說明的中文版才有，畫面程式優先顯示它（見「中文說明」）。`status`：`required`（團隊必備）、`used`、`unused`、`agent`。`new`：還沒在 `kit list` 看過。`changed`：`kit push` 會送它（skill：它資料夾裡任何一個檔案）。
- `needs` 只有 skill、mcp 和外掛有（外掛的是它的 hook 要跑的程式），`packages` 只有 skill 和 mcp 有。skill 的 `packages` 沒有要裝的就不出現，見「skill 需要的程式」。
- 外掛（1.11 起）一定有 `"parts": {"skills": ["…"], "commands": ["…"], "agents": ["…"], "mcp": ["…"], "hooks": true}`：裡面帶了什麼（`skills/<名字>/SKILL.md`、`commands/*.md`、`agents/*.md`、`.mcp.json` 的 `mcpServers`、`hooks/*.json` 或 `plugin.json` 的 `hooks`），名字照 C 語系排序；畫面程式寫成一行「裡面有：…」。
- `blocked`（1.12 起）：一定有（沒有就是 `[]`）。kit 讓工具不載入的東西（見「公司的不動，其他只能透過 kit」），上一次 `kit sync` 寫的：`{"kind": "skill", "name": "ui-ux-pro-max", "tool": "claude", "path": "<它在哪>", "scope": "account"}`。`kind`：`skill`、`mcp`、`plugin`（外掛的 `name` 是 `<外掛>@<marketplace>`）；`tool`：`claude`、`codex`、`omp`（同一個東西每個工具一筆）；`path`：skill 的資料夾、MCP 所在的設定檔、外掛的清單檔；`scope`：`account`（整個帳號）或 `folder`（那時多一個 `"dir"`：那個專案資料夾）。畫面程式給「收進 kit」：`kit collect <網址>` 或 `kit new skill <名字> --from <path>`。
- mcp（1.3 起）一定有：`"type"`（`stdio`、`http`、`sse`）、`"vars": [{"name": "GITHUB_TOKEN", "set": false}]`（它要的環境變數，這台電腦有沒有設）、`"needs"`（同 skill）、`"packages"`：沒有套件是 `[]`，有的話一個
  `{"kind": "npm", "package": "@scope/server", "version": "1.2.3", "ok": false, "had": false, "install": "<要跑的指令>", "bad": ""}`（`kind` 是 `npm` 或 `pip`；`ok`：裝好了，設定會直接跑裝好的；`bad` 不是空的就是 kit 不幫它裝的原因，它照樣在啟動時下載）。按「安裝」跑 `kit install-deps mcp <名字>`。
- `sign`（1.8 起）：這台電腦簽過核准（`kit approve` 記下的核准紀錄還在）才有：`{"approvals": "<核准紀錄的 clone>", "serial": 19, "approved": [{"name": "team", "commit": "<40 字的 commit>"}]}`，畫面程式拿它說「已經簽了，等那台同步」、給簽章的指令。
- `--dir`：多一個 `"here": {"dir", "user", "agent", "folder": {"dir", "why", "items", "agent", "plugins"}, "items": [{"scope", "kind", "name", "path", "tools", "description"}]}`，在那個資料夾開的 agent 另外會讀到的；資料夾不在時有 `"error"`。`--pid`：`here.agent` 是 `kit run` 在那裡開的 agent（`{"name", "source", "rules", "skills", "mcp", "plugins"}`；`plugins` 1.24 起），不是就 `null`。`here.folder.agent`：1.23 起一律 `null`（`kit place` 拿掉了；1.3–1.22 是它放的 agent 的名字）。
- 版本（1.14 起）：每一項一定有 `version`、`upstream`、`installed`、`held`（在每一項的最後面，`--pid` 時再多 `loaded`）：

      "version": {"id": "a1b2c3d4", "date": "2026-11-21", "n": 1, "commit": "<40 字>", "message": "rules: shorter", "dirty": false},
      "upstream": {"commit": "<40 字>", "date": "2026-11-10", "collected": "2026-11-15"},
      "installed": {"claude": {"id": "a1b2c3d4", "at": 1763690000}, "codex": null, "omp": null},
      "held": null, "loaded": "old"

  - `version`：來源**最新**的那一版。「最新」＝上次 `kit sync` 抓到的遠端分支（`origin/<分支>`，這台的 clone 還沒 pull 也算）；clone 比它新（有還沒送出的 commit）或沒有遠端分支時是 clone 的 HEAD。`id`：內容的指紋（8 個 16 進位字），內容一樣，在哪台、哪個來源都一樣：規則、MCP、agent 是那個檔的 git blob hash（`git hash-object`）前 8 個字；技能、外掛是一份清單的 git blob hash 前 8 個字，清單是資料夾裡每個檔一行 `<那個檔的 git blob hash> <資料夾裡的路徑>`（`/` 分隔，照路徑的位元組排序，每行最後換行），不算 `.DS_Store`、`__pycache__/`、`.pyc`、`.pyo`。`date`：最後一次改到這一項的 commit 的日期（`YYYY-MM-DD`，commit 的時區）；`n`：那天有幾個 commit 改到它（至少 1）；`commit`、`message`：那個 commit 和它的第一行。`dirty`：來源裡這一項有還沒 commit 的改動，這時 `id` 是現在檔案的指紋、`commit` 是 `null`（`date`、`n`、`message` 還是最後一次 commit 的，沒有就是 `null`）。來源不是 git repo：`id` 照檔案算，`date`、`n`、`commit`、`message` 是 `null`。
  - `upstream`：`kit collect` 收來的技能、外掛才有（其他是 `null`）：`commit` 是收的那個原作者的 commit，`date` 是那個 commit 自己的日期（不知道是 `null`：0.9.0 以前收的，`kit collect --dates` 補），`collected` 是收進來的日期。
  - `installed`：這台每個工具現在用的那一份，`claude`、`codex`、`omp` 三個都有，沒裝那個工具或沒給那個工具就是 `null`。`id`：那一份的指紋（跟 `version.id` 一樣算；不一樣就是「這台還沒同步」）。`at`：這台換上這個指紋的時間（1970 起的秒數，不知道是 `null`）。kit 每次寫各工具的檔案時記在 `state.tsv`；0.9.0 第一次 `kit sync` 時，已經裝的那些用它的檔案（技能的資料夾、`AGENTS.md`、`~/.claude.json` …）最後改的時間。規則和 MCP 是 kit 存的那份（`~/.config/agentkit/store/`，1.18 起；Claude 的規則也是 `@` 那一份）的指紋。`--dir`：那個資料夾自己的（`kit add --dir`）優先，沒有才用整個帳號的。agent 那一種一定是三個 `null`。
  - `held`（1.17 起有值）：`true`＝這台用 `kit hold` 固定了它，連打 `kit sync` 都不換它；`null`＝沒固定。換新的給 `kit sync --only <種類>:<名字>`。
  - `loaded`（只有 `--pid`）：這個 agent 讀到的是 `"new"`（最新裝的那份）還是 `"old"`（開始的時候還是舊的那份），`"unknown"`：看不出來（不知道是哪種 agent、找不到開始時間、或技能要看對話紀錄卻找不到）；這個工具沒有這一項是 `null`。`--tool` 指定是哪種 agent，沒給就從程式名字猜。規則、MCP、外掛在對話開始時讀：agent 開始的時間早於 `installed.<工具>.at` 就是 `old`（要開新對話；Claude 的技能、外掛也可以 `/reload-plugins`）。技能開始時只讀說明，用到才讀內容：這次對話在 `at` 之前就讀過它才是 `old`，沒讀過或之後才讀是 `new`（Codex、omp 的紀錄沒有讀的時間，用那一輪開始的時間）。
- `here.folder.plugins`（1.13 起）：一定有（沒有就是 `[]`）。這個資料夾加的外掛（`kit add --dir … plugin`，也在 `here.folder.items` 裡，`plugin:<名字>`），一個一筆：`{"name": "unslop", "tools": ["claude", "omp"], "note": "Codex 只能整個帳號裝"}`。`tools`：kit 已經在這個資料夾幫哪些工具裝好了（`claude`、`omp`；沒裝那個工具、git 有記錄那個檔案、或裝失敗就不在裡面）；`note`：給人看的一句話，畫面程式照樣顯示（Codex 沒有資料夾的範圍，在這裡開的 Codex 沒有它）。

### `kit agents --json`

    {"kit": "0.4.0", "tools": ["claude"], "available": {"rule": [...], "skill": [...], "mcp": [...], "plugin": [...]},
     "agents": [{"name", "description", "source", "path", "git", "rules", "skills", "mcp", "plugins", "tools_only", "tools_deny", "prompt"}]}

`available.plugin` 和每個 agent 的 `plugins`：1.24 起。

`git`：`new`（還沒 commit）、`changed`（改過）、`""`（沒改）、`no-git`。

### `kit agents --open --json`（1.21 起）

這台開著的 agent（Herdr 的 `hc ls` 列出、有跑 agent 的；別台機器的不算），哪個在等你、哪個做完了但自己的工作還在跑。跟 Herdr 的 Kit 面板（Agents 清單的「等你」「背景工作中」）同一套判斷，給沒有那個面板的畫面用（例如手機透過 `machine.exec` 叫它）。不用先 `kit init`；沒有 `hc` 是 `[]`。

    {"kit": "0.16.0", "agents": [
      {"address": "t1", "tool": "claude", "waiting": {"since": 1795690000000, "hot": false, "why": "要推上去嗎？"}, "busy": "子 agent 1 個"},
      {"address": "t3", "tool": "omp", "waiting": null, "busy": "npm run build"}]}

- `tool`：`claude`、`codex`、`omp`。照 `hc ls` 的順序。
- `waiting`：在等你就有，不然是 `null`。`since`：從什麼時候（1970 起的毫秒）；`hot`：等了 10 分鐘以上（畫面標紅）；`why`：一行字說等什麼。算法：`blocked`（畫面上在問你、要你允許）10 分鐘以上（`why`：「在等你允許或回答它（畫面上的提問）」）；`done` 而且自己沒有背景 shell 在跑、最後一句在問你（從它停下來算）；`idle`（你看過了）但最後一句在問你、你還沒回（從它說那句話算）；這個終端的 agent 記了 `kit pending`（`why` 是那一筆的字，`since` 是記的時間）。「在問你」：有問號，或「跟我說」「告訴我」「回我」「要不要」「你決定」「你選」「請確認」、句尾「嗎」，但「之後再跟我說」「有需要隨時告訴我」「機器到了跟我說」這種不算。最後一句：Claude Code 是 nvim-jay 的回覆 hook 寫的 `~/.cache/nvim-jay/said/<終端>`；omp、Codex 從它們自己的對話檔（omp 的 session、Codex 的 rollout）讀最後的回覆，取最後一行在問的，沒有就取最後一行。
- `busy`：只有 `done` 的才有（其他是 `null`）：它最新的背景 shell 在跑什麼（Claude Code：它的 Bash 工具丟到背景的；Codex：還開著的 `-lc` 終端；omp：它的 bash 背景工作），沒有就是還在跑的子 agent（「子 agent N 個」：Claude Code 從 hook 寫的 `~/.cache/nvim-jay/subs/<終端>`，omp 從 session 旁邊的子 agent 檔，Codex 從 `parent_thread_id` 接到它的 rollout）。
- Windows：沒有 `ps`，Claude Code、Codex 的背景 shell 看不到（跟 Kit 面板一樣）；Codex 的 rollout 照它的資料夾找最新的。

### `kit tab list --json`、`kit tab show <分頁> --json`（1.22 起）

    kit tab list --json
    {"kit": "0.17.0", "api": "1.22", "tabs": [
      {"tab": "t12", "tool": "claude", "agent": "hello", "dir": "/Users/me/ai", "made": 1795690000, "live": true, "items": 3}]}

    kit tab show t12 --json
    {"kit": "0.17.0", "api": "1.22", "tab": "t12", "tool": "claude", "agent": "hello", "dir": "/Users/me/ai", "made": 1795690000, "live": true,
     "items": [
      {"kind": "skill", "name": "kit-hello", "from": "agent", "below": null, "restart": false},
      {"kind": "mcp", "name": "gerrit", "from": "tab", "below": null, "restart": true}],
     "folder": {"dir": "/Users/me/ai", "items": [{"kind": "rule", "name": "ai-notes"}]},
     "account": [{"kind": "rule", "name": "zh-tw"}]}

- `tool`：上次用哪個工具開；`agent`：一開始從哪個 agent 開（`--agent`），沒有是 `null`；`dir`：上次開在哪個資料夾；`made`：建立的時間（Unix 秒數）；
  `live`：上次開的工具還在跑（macOS、Linux 是工具本身，Windows 是等它的 kit）。macOS 沙箱裡若訊號檢查失敗，會再核對系統是否有同一使用者的該行程。
- `items`：分頁自己的。`from`：`agent`（一開始那個 agent 帶的）或 `tab`（`kit add --tab` 加的）。`below`：資料夾（`folder`）或整個帳號（`account`）也有，開的時候不帶，不然是 `null`。
  `restart`：開著時改了它，要重開那個 agent 才讀得到（Claude 的技能是 `false`）。
- `folder`：分頁開在的資料夾自己加的（`kit add --dir`；沒有是 `{"dir": null, "items": []}`）。`account`：整個帳號的（`kit add`、團隊必備的）。
- 錯誤代碼：`no_tab`（沒有這個分頁）、`below`（`kit add --tab` 下面已經有）、`usage`（分頁名稱只能有英文字母、數字、`. _ -`，最多 64 個字）。
- `kit tab bind <agent> [--tab <分頁>]`（1.25 起；1.26 起寫在 `agent`，沒有另外的 `role`）：這一格從現在起是這個 agent。這格的 Claude 下次開起來用這個 agent 的記憶（`~/.config/agentkit/memory/<agent>/`，綁到同一個 agent 的格子共用；分頁原本的記憶複製過去，已有的同名檔不蓋，分頁那份留著），`kit note`、`kit pending` 記下這個 agent；也記下上面的程式、它的資料夾和對話（`session`）。用 `kit open --agent` 開的格子記憶照舊是分頁自己的，綁了才換。`kit tab bind` 沒給 `--tab` 用 `KIT_TAB`，沒有再用 Herdr 的 `HC_TERMINAL_ID`；錯誤代碼 `no_agent`（沒有這個 agent）、`no_tab`（不知道是哪一格）。
- `kit tab resume <分頁> [--claude] [--json]`（0.32.7 起，1.54；`--claude`：上次開的是 Codex 時，接回它原來的 Claude 對話，#1430）：那一格的 agent 結束了、只剩 shell 時，接回它上次的 Claude 對話：用 `hc send --force <分頁>` 在那一格打 `kit open claude --tab-env HC_TERMINAL_ID -- --resume <對話>`（shell 本來就在那個資料夾）。對話從哪來：Claude 開起來時 kit 的 SessionStart 鉤子（`kit sync --hook`）把 Claude 給的 `session_id` 記在那一格的 `tab.tsv`（`session`），只記這一格自己的 Claude（`tab.tsv` 的 `pid` 是它，Windows 是等它的 kit），它裡面再跑的 `claude -p` 不算；`/clear`、接回別的對話時跟著換；`kit tab bind` 也會記。沒記到時（0.32.14 起），改讀 `hc get <分頁> --json`：前景程式的 `argv`、再來是那一格開起來時的 `argv` 裡 `--resume <對話>`（或 `-r <對話>`）的那個。`--json` 印 `{"kit": "0.32.7", "api": "1.54", "tab": "t12", "tool": "claude", "session": "<對話>", "typed": "<打進去的那行>"}`。錯誤代碼：`no_tab`（kit 沒有這個分頁）、`no_session`（沒記到對話，或上次開的不是 Claude：訊息說要自己在那一格打什麼）、`live`（agent 還在跑）、`not_found`（Herdr 沒有這一格）、`unreachable`（這台沒有 hc，或 hc 打不進去）、`usage`（別台的格子 `<機器>/<格子>`：kit 不轉過去，訊息給 `hc exec --on <機器> -- kit tab resume <格子>`，在那台跑）。

### `kit push [--to 來源] [--dry-run] --json`

一行：

    {"source": "team", "dir": "<來源資料夾>", "push": "pr", "dry_run": true,
     "files": ["skills/b/SKILL.md"], "skipped": ["notes.txt"], "commit": "kit: update skill:b",
     "branch": "kit/b-20261113", "into": "main", "remotes": ["origin"],
     "sent": false, "pr_url": null, "compare_url": "https://gitea.example/acme/team/compare/main...kit/b-20261113"}

- `files`：要送（或送了）的檔案；`[]`＝沒有要送的（這時 `commit`、`branch`、`into` 是 `null`，`remotes` 是 `[]`）。`skipped`：改了但不會送的檔案。
- `push: "pr"`：`branch` 是新開的 `kit/...` 分支，`into` 是 PR 要合進的分支，`remotes` 是 `["origin"]`。`pr_url`：自動開好的 PR（沒有 token 或沒開成就是 `null`）；`compare_url`：自己開 PR 的網址（不知道 Gitea 在哪就是 `null`）。送出後改的檔案移到那個分支，PR 合併、`kit sync` 後才回來。
- `push: "direct"`：`branch` 是現在的分支，`into`、`pr_url`、`compare_url` 是 `null`，`remotes` 是會推過去的每個 remote。
- `sent`：真的 commit 並推出去了（`--dry-run` 一定是 `false`）。
- 沒有 `--to`：在有 `kit.yaml` 的資料夾裡就是它，不然是第一個來源。要送前先 `--dry-run --json` 給人確認，再不帶 `--dry-run` 送；兩次的 `files` 不一樣就表示中間有人改過。

### `kit push --status [--to 來源] --json`、`kit push --auto [--force] [--json]`（1.62 起）

`kit push`（`--dry-run` 也是）一邊做一邊把做到哪寫在 `~/.config/agentkit/push/<來源>.json`（整份寫好才換上）。`--status` 只讀這些檔，不跑 git、不跑 kit check，畫面程式可以每 2 秒問一次：

    {"pushes": [{"source": "home", "dry_run": false, "step": 2, "of": 5, "text": "跑 kit check",
                 "started": 1796821250000, "beat": 1796821252000, "pid": 4242, "done": false, "result": null, "stalled": false}]}

- `step`／`of`：第幾步、共幾步（`push: direct` 5 步：列出要送的檔案、跑 kit check、看 remote 有沒有新的 commit、commit、推到每個 remote；`push: pr` 6 步，最後一步是開 PR）。`text`：現在在做什麼（等別的 kit 跑完時是「等另一個 kit 跑完」）。
- `started`、`beat`：開始、最後一次更新（Unix 毫秒）；跑很久的步驟（kit check、等別的 kit）每 5 秒左右更新一次 `beat`。`pid`：在跑的 kit。
- `done`：做完了（`text` 是「送出了」「沒有要送的」「試跑完（沒有送）」或「沒送出」）；`result`：做完時 `{"sent", "pr_url", "error"}`（`error`：停下來的原因，沒有是 `null`），還在跑是 `null`。
- `stalled`：還沒做完，卻 45 秒沒更新，或那個 kit 已經不在了（被關掉）。
- `--to`：只看那個來源（沒送過就是 `[]`）。

`--auto`：把 agent 留在來源裡、還沒送的改動送出去，每個來源照一般的 `kit push` 送（kit check、commit 的 hook 一樣會擋，什麼都不替站長同意）。這些先不送、說原因：10 分鐘內改過的檔案（可能還有人在改）、那個來源正在送、在等站長放行檔案（這台的 `kit pending` 有 `allow-<來源>`）；kit check 不過、commit 被 hook 擋下的也算「沒送」。最多 10 分鐘跑一次（`~/.config/agentkit/push/auto.stamp`），`--force` 只是不管這個。`--json` 印：

    {"throttled": false, "sources": [{"source": "home", "result": "sent", "why": null, "pr_url": null}]}

`result`：`sent`、`skipped`（`why` 寫原因）或 `failed`（例如推不上去）；10 分鐘內跑過是 `{"throttled": true, "sources": []}`。Claude 停下來時（Stop hook，`kit task stopcheck --hook`）kit 在背景跑 `kit push --auto`，不等它、它失敗也不影響 hook，寫的字在 `~/.config/agentkit/push/auto.log`。環境變數 `KIT_PUSH_AUTO=0` 時不跑。

### `kit collect <網址> --look [--path 資料夾] [--ref 分支] [--to 來源]`

    {"source", "dir", "push", "url", "ref", "id", "commit", "allowed", "can_allow",
     "skills": [{"path", "name", "valid", "description", "license", "scripts", "skipped", "exists", "dest"}]}

外掛（repo 最外層或 `--path` 有 `.claude-plugin/plugin.json`）：`skills` 只有一項，多一個 `"kind": "plugin"`，`dest` 是 `plugins/<名字>/.claude-plugin/plugin.json`，`scripts` 是外掛裡會跑的程式（`--skip` 的不算）。

只下載來看、什麼都不寫。`url`、`ref`：repo 的網址和分支（給的是網頁網址時是拆出來的，`ref` 1.8 起；空字串＝預設分支），收的時候照這兩個給。`allowed`：作者在 `collect_sources`；`can_allow`：不在，但自己的來源可以用 `--allow` 加。`exists`：`collected`（之前收過）、`own`（自己寫的同名 skill）、`""`。

### `kit outdated [--to 來源] --json`（1.8 起）

收來的 skill 原作者現在是哪個 commit（每個都用 `git ls-remote` 問，不下載）。沒給 `--to`：你所在資料夾的來源（有 `kit.yaml` 的話）和每個來源；
只列你是維護者的來源（`kit.yaml` 沒列 `maintainers` 的都算），不是的就略過，不報錯。

    {"kit": "0.6.8", "api": "1.8", "at": 1763190000,
     "skills": [{"source": "my-lib", "name": "tdd", "url": "https://git.example.org/a/r", "path": "skills/tdd", "ref": "",
                 "commit": "<收的時候的 commit>", "now": "<原作者現在的 commit，連不到是空字串>", "state": "new"}]}

`state`：`latest`（一樣）、`new`（原作者有新的：`kit collect <name> --to <source>` 收新版）、`unreachable`（連不到：repo 不見了、改名、
改成私人，或這台沒網路）、`skipped`（作者已經不在 `collect_sources`，沒去問）。`ref` 空字串＝原作者的預設分支。原作者只把那個資料夾刪掉，`kit collect` 時才會知道。

### `kit outdated --diff <名字> [--file <檔案>] [--to 來源] --json`（1.16 起）

收來的 skill 從收的時候到原作者現在，那個資料夾改了什麼。kit 只下載收的那一版之後的歷史和要比的檔案內容（不下載整個 repo），
存在 `~/.config/agentkit/cache/outdated/`，一小時沒用就刪。沒給 `--to`：第一個收過它的來源。

    {"kit": "0.11.0", "api": "1.16", "source": "my-lib", "name": "tdd", "url": "https://git.example.org/a/r", "path": "skills/tdd", "ref": "",
     "commit": "<收的時候的 commit>", "commit_date": "2026-11-09", "now": "<原作者現在的 commit>", "now_date": "2026-11-19", "license": false,
     "commits": [{"commit": "<id>", "date": "2026-11-19", "subject": "<commit 的第一行>"}],
     "files": [{"path": "SKILL.md", "status": "M", "added": 40, "removed": 34}]}

`commits`：動到這個資料夾的 commit，新的在前，最多 100 個，不含合併用的 commit。`files`：路徑相對於那個資料夾；`status` 是 `A`（新增）、
`M`（改了）、`D`（刪了）；`added`、`removed` 是幾行，二進位檔是 `null`。`license`：原作者 repo 最上層的授權檔也改了。
加 `--file <files 裡的 path>`：`{"kit", "api", "name", "file", "commit", "now", "diff": "<git diff 的文字>", "diff_cut": false}`，
`diff` 最多 200000 個字元，超過就切掉、`diff_cut` 是 `true`。錯誤 code：`not_found`（沒收過這個名字）、`not_allowed`（作者已經不在
`collect_sources`）、`unreachable`（連不到原作者，或抓不到那兩個版本）。

### `kit new mcp [名字] --config <檔案|-> [--to 來源] --look`（1.3 起；Windows 的標準輸入：`--config` 後面不接檔案）

一行：

    {"name": "github", "source": "team", "path": "<會寫的檔案>", "exists": false, "type": "stdio",
     "yaml": "# 用 kit new mcp --config …\ncommand: npx\n…",
     "secrets": [{"where": "env.GITHUB_PERSONAL_ACCESS_TOKEN", "var": "GITHUB_PERSONAL_ACCESS_TOKEN"}],
     "vars": ["GITHUB_PERSONAL_ACCESS_TOKEN"], "requires": ["node"],
     "packages": [{"kind": "npm", "package": "@modelcontextprotocol/server-github", "version": "2025.4.8", "bad": ""}],
     "warnings": []}

- 什麼都不寫。貼上的內容放在檔案裡給 kit（`-`：從標準輸入讀），kit 不會印出、不會存下任何值，只有變數名字。
- `yaml`：會寫進 `path` 的內容（整個檔案）。`exists`：已經有這個名字的 mcp（`path` 就是它）；這時不加 `--look` 會失敗（`exists`）。
- `secrets`：換成 `${var}` 的值在哪裡（`env.名字`、`headers.名字`、`url`、`args[第幾個，從 1 算]`）。`vars`：它要的環境變數（`${名字}`，有 `:-預設` 的不算）。`requires`：它要的程式（`node`、`uv`、`python`、`docker`）。
- `packages`：`version` 是空的表示沒固定（查不到最新版本，`warnings` 會說）；`bad` 不是空的就是 kit 不幫它裝的原因。
- `warnings`：給人看的字（略過的設定、npm 的範圍或標籤固定在哪一版等）。
- 錯誤看上面的表（`bad_config`、`several_servers`、`not_found`、`no_name`、`bad_name`、`usage`、`not_init`、`no_source`）。`several_servers` 時讓人選一個，再帶名字跑一次。
- 寫進去：同樣的指令拿掉 `--look`（動作類指令）。

### `kit context --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--detail [--fresh]]`

一行 JSON，欄位見上面「agent 的 context 用了多少」和「context 細項」。找不到資料不算失敗：`used`、`window`、`pct` 是 `null`（`--detail` 時另外有字串 `error` 寫原因）。參數不對時印給人看的字、exit 不是 0（不是上面的錯誤 JSON）。

### `kit files --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--git] --json`（1.1 起；`turns` 1.2 起）

一行：

    {"tool": "claude", "log": "<紀錄檔>", "dir": "<agent 的資料夾>",
     "files": [{"path": "/work/app/src/main.py", "tag": "edit", "exists": true},
               {"path": "/work/app/README.md", "tag": "read", "exists": true}],
     "turns": [{"n": 12, "at": "2026-11-13T03:41:07Z", "text": "登入頁的錯誤訊息改成中文",
                "files": [{"path": "/work/app/src/main.py", "tag": "edit", "exists": true}]},
               {"n": 11, "at": "2026-11-13T03:20:45Z", "text": "先看一下 README",
                "files": [{"path": "/work/app/README.md", "tag": "read", "exists": true}]}]}

- `tool`：`claude`、`codex`、`omp`（看不出來是 `""`，不認得的照 `--tool` 寫的）。`log`：讀的紀錄檔（Claude：主對話的那個；找不到是 `""`）。`dir`：agent 的資料夾（`--dir`，或它現在的資料夾）。
- `files`：最新的在前面，同一個路徑只有一個（按最後一次碰它的時間排序），最多 200 個（含 `--git` 加的）。`path` 是絕對路徑；有磁碟機代號的（Windows）寫成 `C:/x/y`（`/`，代號照紀錄裡的寫法），比對時不分大小寫。
- `tag`：`read`（讀過）、`edit`（改過；Codex 刪掉、搬走的也算）、`write`（整個寫、新增）、`git`（`--git` 加的，`git status` 有變動）。總表與每輪各自保留最近的 `edit` 或 `write`，只有讀過才標 `read`。之後可能加新的 tag（minor 加一）：不認得的當作 `edit`。
- `exists`：現在是不是一個檔案。不在的只會是 `edit` 或 `write`（讀過但不在的、`git` 的不列）。
- `turns`（1.2 起，在 `files` 後面、`note` 前面）：照人送出的每一則訊息分組（像 Claude Code 的 `/rewind`）：那則訊息之後、下一則之前 agent 碰過的檔案。最新的一則在前面；只列有檔案的，最多 30 則，每則最多 50 個檔案（新的在前，同一個路徑一個，按這一輪最後碰它的時間排序，標記只看這一輪；`exists` 跟 `files` 一樣，讀過但不在的不列）。`--git` 加的不在這裡（只在 `files`）。
  - `n`：第幾則，從 kit 讀到的那段紀錄裡最早的一則算 1。紀錄檔只讀了後面（`KIT_CTX_TAIL`）時，讀到的第一則訊息之前碰的檔案自成一組：`n` 是 `0`、`at` 和 `text` 是 `""`，排在最後。
  - `at`：那則訊息在紀錄裡的時間，換成 UTC 的 `YYYY-MM-DDTHH:MM:SSZ`（沒有小數）；紀錄裡沒有就是 `""`。
  - `text`：那則訊息的開頭：連在一起的空白（含換行、tab）變成一個空格，控制字元拿掉，頭尾空白去掉，最多 30 個字（字，不是 byte），截掉的話後面加 `…`。開頭的 `<system-reminder>…</system-reminder>` 跳過。`<hc from="X">…</hc>`（用 hc 從別的終端機傳來的）寫成 `hc X：` 再接內容的開頭（`</hc>` 拿掉），整個一樣最多 30 個字。照 JSON 規則跳脫。
  - 哪些算「人送出的訊息」：Claude：主對話紀錄裡有文字的使用者訊息；工具結果、`isMeta`、`isCompactSummary`（壓縮後的摘要）、斜線指令和它們的輸出（`<command-name>`、`<command-message>`、`<local-command-stdout>`、`<local-command-caveat>`、`Caveat:`）、`[Request interrupted…`、背景工作的通知（`<task-notification>`）、`!` 指令（`<bash-input>` 等）、只有圖片的都不算。sub-agent 自己收到的指示不算；sub-agent 碰的檔案算在「那個時間點（含同一刻）之前最後一則」主對話訊息那組。Codex：`user_message` 事件和 `UserMessage` 項目（同一則兩種都寫的版本算一則；它自己的指示、環境資訊不算）。omp：它的使用者訊息。
  - `text` 是 kit 第一個從紀錄裡拿出「說了什麼」的欄位：只有每則訊息開頭這最多 30 個字，其他的對話內容還是不拿、不印、不存。
- 找不到紀錄檔（或不認得那種 agent）不算失敗：`files` 是 `[]`（`--git` 的照樣有）、`turns` 是 `[]`、`log` 是 `""`，最後另外有 `"note"`（給人看的原因）。
- 參數不對：exit 1，`{"error": {"code": "usage", ...}}`。

### `kit used --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] --json`（1.10 起）

一行：

    {"tool": "claude", "log": "<紀錄檔>", "dir": "<agent 的資料夾>", "turn": 12,
     "skills": [{"name": "ponytail-review", "plugin": "ponytail", "count": 2, "turn": 12},
                {"name": "brainstorming", "count": 1, "turn": 3}],
     "mcp": [{"name": "kit-ping", "count": 4, "turn": 9}]}

- `tool`、`log`、`dir`：跟 `kit files` 一樣。`turn`：最後一則人送出的訊息是第幾則（從紀錄檔的開頭算，怎麼算一則跟 `kit files` 的 `turns` 一樣；沒有是 `0`）。
- `skills`、`mcp`：用過的，`turn` 大的（最近用的）在前面，一樣的話後用的在前面。`name`：skill 的名字（Claude 的外掛 skill 去掉 `外掛:`）；MCP 伺服器的名字（Claude、Codex 照它們寫的；omp 把名字裡不是英數字和 `_` 的換成 `_`，kit 拿它設定裡的 MCP 對回原本的名字，對不到的取到最後一個 `_` 之前）。`count`：幾次。`turn`：最後一次用是在第幾則訊息之後（sub-agent 用的算在那個時間點之前最後一則；第一則之前的是 `0`）。
- `plugin`：這個 skill 是 kit 哪個外掛的（來源的 `plugins/<外掛>/skills/<名字>/`）；不是外掛的沒有這個欄位。
- 畫面程式：`turn` 跟最上面的 `turn` 一樣就是「剛剛」（最後一則訊息之後用的）。
- 找不到紀錄檔不算失敗：`skills`、`mcp` 是 `[]`、`turn` 是 `0`，最後另外有 `"note"`。參數不對：exit 1，`usage`。

### `kit note --pid <pid> --json`（1.4 起）

那個 agent 現在寫的進度（`kit note`），一行：

    {"pid": 4321, "session": null, "tool": "claude", "dir": "/home/me/proj", "at": 1794641193, "text": "改好 parser；下一步跑測試\n目標：修 #12", "tab": "t7", "agent": "dev", "task": 3}

- `text`：一或兩行（`\n` 分開）；沒寫過、那個程式已經結束後被清掉、或程式編號換了人用：`text`、`tool`、`dir`、`at` 都是 `null`（exit 0）。
- `session`（1.5 起）：Codex 在沙箱裡寫的（記在對話名下）是那個對話的編號，其他是 `null`。`--history` 裡這種的 `pid` 是 `null`。
- `at`：寫的時間（Unix 秒）。`dir`：寫的時候那個程式的資料夾（Windows 是 kit 跑的資料夾）。
- `kit note --history --json [--dir 資料夾]`：`{"dir": "...", "notes": [上面那種，新的在前，最多 20 則]}`。
- `tab`、`agent`（1.25 起；1.25 叫 `role`）：寫的時候在哪一格（`KIT_TAB`，沒有就 Herdr 的 `HC_TERMINAL_ID`）、那格的 agent（`kit tab bind` 或 `kit open --agent` 的），沒有是 `null`；`--history` 每則也有。`kit note --history --agent <名字> [--json]`：那個 agent 在任何格子、資料夾寫的（JSON 開頭是 `"agent"` 不是 `"dir"`）。
- `task`（1.29 起，放在最後）：剛寫的時候是這句寫進的任務編號；只讀的時候是那一格現在接的任務（`tab.tsv` 的 `task`）；沒有是 `null`。`--history` 沒有這一欄。
- 參數不對：`usage`；寫的時候：找不到 agent `no-agent`、太長或超過兩行 `too-long`、寫不進去（Codex 的沙箱還沒開放）`no-write`。

### `kit status --json`（1.3 起）

這個帳號用的是哪一版：kit 的版本和 api、kit 本身和每個來源現在在哪個 commit，用核准紀錄的帳號再加上核准的 commit。
給畫面程式顯示「每台、每個帳號用哪一版，是不是核准的那一版」。

    {
      "kit": "0.4.1",
      "api": "1.2",
      "user": "alice",
      "at": 1763000000,
      "self": {"name": "agentkit", "commit": "<40 字的 commit>", "approved": "<40 字的 commit>"},
      "approvals": {"serial": 7, "used": 7, "valid": true},
      "pending": [
        {"kind": "sign", "name": "team", "what": "team 有 3 個新 commit 等核准", "commits": 3, "head": "<40 字的 commit>", "since": 1763000000000, "machine": "server"},
        {"kind": "owner", "id": "core-0001", "what": "要你同意：裝伺服器的 core 0001", "since": 1763000300000, "machine": "server", "dir": "/srv/app", "pid": 4242, "up": [4242, 4100, 3988], "tab": "t12", "agent": "root", "choices": ["裝", "先不要"]}
      ],
      "tasks": [
        {"id": 3, "title": "修 parser 的 bug", "channel": "agentkit", "state": "doing", "agents": ["dev"], "tabs": ["t7"], "since": 1763000000000, "at": 1763000600000, "last": {"at": 1763000600000, "kind": "reply", "agent": "dev", "tab": "t7", "text": "改好了，在跑測試", "extra": null}, "said": {"at": 1763000600000, "kind": "reply", "agent": "dev", "tab": "t7", "text": "改好了，在跑測試", "extra": null}, "private": false}
      ],
      "office": {"boss": "boss", "tab": "t3"},
      "channels": [
        {"name": "web", "repos": ["web", "api"], "agents": ["dev", "box/t2"], "configured": true, "tasks": {"new": 1, "doing": 2, "review": 0, "verify": 0, "done": 3}}
      ],
      "sources": [
        {"name": "team", "source": "<網址或資料夾>", "dir": "<clone 的資料夾>", "commit": "<40 字的 commit>", "approved": "<40 字的 commit>"}
      ]
    }

- `kit`：kit 的版本（跟 `kit --version` 一樣）。`api`：`kit api` 印的（字串）。`user`：帳號名稱。`at`：印出來的時間（Unix 秒數，整數）：畫面程式讀的是存下來的檔案時，看它就知道有多舊。
- `self`：kit 本身的 clone（安裝時記下、`kit self-update` 更新的那個）。`name`：它 origin 網址的 repo 名字（沒有 origin 就是資料夾的名字），也就是 `approved.txt` 裡用的名字。`commit`：裝的那個 commit（完整 40 字；1.39 起，`kit self-update` 不再動 clone 的 HEAD；安裝時沒記的是 clone 現在的 commit），不是 git repo 就是 `null`。不知道 kit 從哪個 clone 裝的（沒用安裝程式裝）時，整個 `self` 是 `null`。
- `approvals`：這個帳號沒用核准紀錄（`kit init` 沒給 `--approvals`）就是 `null`。有用的話：
  - `serial`：本機那份 `approved.txt` 的 serial（沒有檔案或不是數字是 `null`）。
  - `used`：kit 上次換版本時用的 serial（還沒換過是 `null`）。
  - `valid`：`approved.txt` 的簽章是對的（用 signers 檔驗，跟 `kit sync` 一樣）。檔案不在、簽章不對都是 `false`。只看簽章：`serial` 比 `used` 小的清單 kit 也不會用，畫面程式要自己比。
- `self_update_approvals`、`self_update_signers`（放在 `approvals` 後面）：`machine.yaml` 有寫這兩行其中一行（只核 kit 本身，見「只更新 kit 本身時核簽章」）才有，值照 `machine.yaml` 寫的，讀不出值是 `null`。沒寫就沒有這兩欄；`approvals` 的意思不變。
- `pending`（1.6 起）：在等人處理的事，沒有就是 `[]`。現在只有一種：
  - `kind` 是 `"sign"`：用核准紀錄的帳號，某個來源（或 kit 本身）上次 `kit sync` 抓到的遠端最新 commit，比 `approved.txt` 核准的新，在等簽核的人簽。`name`：來源名字（`approved.txt` 用的）；`what`：給人看的一句話；`commits`：還沒核准的 commit 數；`head`：遠端最新的 commit；`since`：最早那個還沒核准的 commit 的時間（Unix 毫秒）；`machine`：這台的主機名稱。從來沒核准過的來源，`what` 是「X 還沒核准過」。
  - 只在核准清單有效（`valid` 是 `true`）時算；跟其他欄位一樣不連網，看的是上次 `kit sync` 抓到的。簽章還是在簽核的電腦上親手做（`kit approve`），畫面程式只顯示。
  - 沒用核准紀錄的帳號、Windows 版：沒有 `"sign"`。
  - `kind` 是 `"owner"`：agent 或服務用 `kit pending add` 記的、在等你同意的事（上面「在等你同意的事」）。`id`：`kit pending done` 用的名字；`what`：那句話；`since`：第一次記的時間（Unix 毫秒）；`machine`：這台的主機名稱；`dir`：記的 agent 所在的資料夾（`--keep` 時是跑指令的資料夾）；`pid`：記在哪個程式名下，`--keep` 時 `null`；`up`（1.8 起）：那個程式和它上面的程式（最多 12 個，`--keep` 時從跑指令的程式算起），畫面程式拿它找 agent 在哪個終端機（中間隔著 `sudo`、`ssh` 也找得到）；`choices`（1.27 起）：`--choice` 給的選項，沒有就是 `[]`，你選了就跑 `kit pending answer <id> -- <選項>`；`task`（1.29 起）：在哪張任務卡上問的（任務卡裡這個名字最新的 `ask` 行，而且不早於 `since`），沒有是 `null`；`sign`（1.34 起，放在最後）：`kit pending add --sign` 記的、要按指紋簽（手機或 Mac）的是 `true`，不然 `false`。記的 agent 已經結束的不列。Windows 版也有。
  - 之後可能多別的 `kind`，畫面程式看不懂的 `kind` 照 `what` 顯示就好。
- 瘦身和不變就不送（0.32.40 起，kit api 1.67，手機量到 348 KB 有 265 KB 是行動）：`kit status --json --lite`：做完的行動只留 `k`、`text`（80 字，多的截掉加 `…`）、`agent`、`after`、`done`，拿掉 `proof`、`at`、`wait`、`now`；沒做完的照舊。`--since-hash <上次的 hash>`：這次的內容（最上面的 `at` 那行不算）跟上次一樣就只回 `{"same": true, "hash": "<h>"}`，不一樣回整包，最後多 `"hash"`；第一次給空字串。`--with patrol,mine`：整包最後多 `"patrol"`、`"mine"`，內容跟 `kit office patrol --json`、`kit office mine --json` 一樣（拿不到是 `null`；Windows 版沒有 `mine`，給 `null`），一次 exec 拿齊；跟 `--since-hash` 一起用時 hash 算全部。電腦 Kit 面板和手機都用這一支。
- `tasks`（1.28 起）：還沒做完的任務卡（上面「任務卡」），新的在前，最多 30 張；更舊的只列跟你有關的（`for_you` 不是 `none`，不管幾張），沒有就是 `[]`。要全部有幾張，把 `channels` 每個頻道 `tasks` 裡 `done` 以外的加起來。`id`：編號；`title`：標題；`channel`：頻道（沒有是 `null`）；`state`：`new`、`doing`、`review`、`verify`；`agents`、`tabs`：現在接著它的 agent、格子；`since`：開的時間、`at`：最後一次有動靜的時間（Unix 毫秒）；`pages`（1.60 起）：掛在卡上的說明頁和設計稿（`kit task say --page 檔案`，或話裡寫「說明頁 <名字>」kit 自己找 agent-page 的同名頁），每個 `{path, title, machine, tab, at}`，`machine` 是別台的檔（那台的路徑）才有；卡上有別台的格時，kit 用 `hc put` 把這台的頁送過去，話後面附它在那台的路徑；`said`（1.60 起）：格子自己說的最新一句（`kit task say` 的 reply，不算 home/jay 這類程式送的、不算巡邏；清單第二行用，沒有是 `null`）；`last`：最後說的一句（`kit task say`，沒有是 `null`），欄位跟 `kit task show --json` 的 `thread` 每一項一樣：`at`、`kind`（`reply`、`fyi`、`notice`）、`agent`、`tab`（你說的兩個都是 `null`）、`text`、`extra`（`--to` 的 agent）；`private`：`--private` 開的，`title` 是「（私人）」、`last` 是 `null`；`asks`（1.29 起，放在 `private` 後面）：在這張上問、還在等你的 `kit pending` 名字（任務卡的 `ask` 行裡，那一筆還在、而且不是在這行之後才重新記的），先問的在前，沒有是 `[]`；`acts`（1.30 起，放在 `asks` 後面）：這張的行動（`kit task act`），照編號排，每項 `k`（編號）、`text`、`agent`（`--agent`，沒給就是記的那一格的 agent，沒有是 `null`）、`after`（等的行動編號，例如 `[1, 2]`）、`done`（`true`／`false`）、`proof`（1.56 起：標做完時的 `--proof`，沒有是 `null`）、`at`（記的時間，Unix 毫秒）、`wait`（1.38 起，放在最後：它在等的事件，沒有是 `null`；欄位見上面「等事件」），沒有是 `[]`，私人的在 `kit status --json` 裡是 `[]`；`kit status --json` 每張最多給 50 項：沒做完的全給，剩下的名額給編號最大的做完的，還有做完的沒列時後面多 `acts_more`（幾項；全部有幾項＝列出的＋它，`kit task show --json` 照舊全給）；`meets`（1.32 起，放在 `acts` 後面）：這張的會議（`kit task meet`），照編號排，每項 `m`（編號）、`topic`（題目）、`with`（問的 agent）、`open`（還沒結論是 `true`）、`at`（開會的時間，Unix 毫秒）、`replies`（`with` 裡已經回的 agent 數：會議之後、結論之前說過 `reply` 的），沒有是 `[]`，私人的在 `kit status --json` 裡是 `[]`。`asking`（1.45 起，放在 `meets` 後面）：你在卡上說的話還沒回的最早那句 `{"at": <Unix 毫秒>, "to": "送給誰"}`，沒有是 `null`；`thread`（和 `last`）裡你說的話多 `answered`（上面「任務卡」）。`kit task list --json` 印 `{"tasks": [...]}`，每張一樣的欄位（私人的照樣給）；`kit task show --json`、`kit task new --json` 印一張，再多 `goal`、`verify`、`why`、`bounds`（1.43 起；沒有是 `null`）和 `thread`（每一行都在，`kind` 還有 `new`、`set`（`text` 是值、`extra` 是哪一欄）、`take`、`off`、`done`（`text` 是下次怎麼改）、`note`（`text` 兩行時中間是 `\n`）、`ask`、`answer`（`extra` 是 `kit pending` 的名字）、`act`（`extra` 是「等的編號`|`agent」）、`actdone`（`extra` 是編號）、`meet`（`text` 是題目、`extra` 是 agent，用 `,` 隔開）、`meetend`（`text` 是結論、`extra` 是會議編號）、`wait`（`text` 是「種類:鍵」、`extra` 是「編號`|`該到的時間」）、`met`（`text` 是說明、`extra` 是「編號`|`結果」）；CI 進度的 `prog` 行不在 `thread` 裡，只在那個等的 `progress`）。Windows 版也有。
- `office`（1.31 起，放在 `tasks` 後面）：辦公室的主管（上面「辦公室」）。`boss`：`office.conf` 的 `boss=`（沒有是 `"boss"`）；`tab`：綁那個 agent 的格子，沒有（或名字不對）是 `null`。Windows 版也有。
- `channels`（1.38 起，放在 `office` 後面）：頻道，每項跟 `kit channel list --json` 的一項一樣（`name`、`repos`、`agents`、`configured`、`tasks`、`lead`（1.44 起）），照名字排，沒有是 `[]`。跟 `tasks` 一樣讀這台的（有 `tasks=` 的機器不轉到放卡片那台）。Windows 版也有。
- `hold`（0.32.14 起，放在 `relaunch` 前面）：現在在 `office.conf` 的 `hold=HH:MM-HH:MM [D-D]` 時段裡（星期 1 一到 7 日，沒寫是 1-5，這台的時間；例如下單機盤中 `hold=08:30-13:40`）就是那個字串，不在就是 `null`。時段裡 `relaunch` 一律是空的（Kit 面板不重開任何 agent），`kit self-update` 不更新（錯誤代碼 `held`；真的要：`KIT_HOLD_OK=1`）。Kit 面板只照 `relaunch` 重開，所以時段裡不會重開這台的 agent。
- `compact`（1.53 起，放在 `relaunch` 後面）：Kit 面板的「自動壓縮」每格做到哪，`[{"address", "state", "at"}]`。`state`：`queued`（排了）、`sent`（壓縮中）、`done`（剛壓縮完）；`at`：記下的時間（Unix 秒數）。超過 30 分鐘的不列。桌面和手機都讀這裡畫，不各自存。由 Kit 面板跑 `kit compact <位址> queued|sent|done|clear` 記（`clear`：拿掉那格），存在 `~/.config/agentkit/compact.tsv`。Windows 版也有。
- `sources`：跟 `kit list --json` 的 `sources` 同樣順序，同樣的 `name`、`source`、`dir`；沒有來源時是 `[]`。`commit`：那個資料夾現在的 commit，不是 git repo（或還沒 clone）就是 `null`。
- `approved`（`self` 和每個來源都有）：`approved.txt` 裡那個名字的 commit。只有 `valid` 是 `true` 才有；沒用核准紀錄、簽章不對、清單裡沒有這個名字都是 `null`。`commit` 和 `approved` 一樣＝在用核准的那一版。
- 只讀這台已經有的：**不連網**（不 clone、不 pull、不 fetch；核准紀錄也只看上次 `kit sync` 拿到的那份，所以不一定是遠端最新的），**什麼都不寫**，也不等別的 kit 跑完（不拿鎖）。
- 還沒 `kit init` 也能跑：`sources` 是 `[]`、`approvals` 是 `null`，exit 0。
- 畫面程式不能直接問的帳號（例如 root）：讓那個帳號自己跑 `kit status --json > <檔案>`（例如定時跑），畫面程式讀那個檔案。輸出本身是完整的，不用再問別的。
- Windows 版的 kit 沒有核准紀錄的功能：`approvals` 和每個 `approved` 一律是 `null`（machine.yaml 有設 `approvals` 時，stderr 會說）。
- 參數不對（沒有 `--json` 也算）：exit 1，`{"error": {"code": "usage", ...}}`。

### `kit add|rm [--dir 資料夾] <種類> <名字>… --json`、`kit sync … --json`（1.19 起）

做的事跟不加 `--json` 一樣，最後印一行：這次告訴了這台哪些開著的 agent（見「改了之後告訴開著的 agent」）：

    {"kit": "0.14.0", "agents": [{"address": "t3", "tool": "omp", "need": "reload", "sent": false, "queued": true}]}

- `agents`：這次的改動碰得到的每個開著的 agent（Herdr 的位址、`claude`／`codex`／`omp`），沒改到什麼、沒有 `hc`、或加了 `--no-tell` 是 `[]`。
- `need`：`"reload"`（送 `/reload-plugins` 或一句話）、`"relaunch"`（要重開才讀得到：不送 `/reload-plugins`；加的規則照樣送那句話。0.32.2 起看 `office.conf` 的 `relaunch=`：`auto`（沒寫就是）不問你，記在 `kit status --json` 的 `relaunch`（`[{"address", "tool", "what"}]`，那個 agent 重開了、程式不在了就拿掉），Kit 面板照它自己重開接回，`kit sync` 也順手撤掉還掛著的 `relaunch` 那題；`ask`：照舊記一題 `kit pending` 的 `relaunch` 等你同意）、`"none"`（它自己會看到）。
- `queued`：Herdr 留著，它停下來就打進去（`hc send --queue`）；`sent`：已經打進去了（舊的 hc：只送給閒著的）。兩個都是 `false` 而 `need` 不是 `"none"`：沒送出（在忙、或 hc 失敗），stderr 有要自己打的字。
- 畫面程式自己送 `/reload-plugins` 的話加 `--no-tell`，免得送兩次；或改成讀這裡的結果。

### 動作類指令

這些印給人看的字（不要解析），程式只看 exit code（0＝成功），失敗時把 stdout、stderr 顯示給人看：

    kit add|rm [--dir 資料夾] rule|skill|mcp|plugin <名字>   （要知道告訴了哪些 agent 的話加 --json，見上面）
    kit agent <名字> add|rm rule|skill|mcp|plugin <東西>   （plugin：1.24 起）
    kit agent <名字> delete   （1.26 起：從它的來源拿掉，git 有的用 git rm；之後 kit push 送出。錯誤代碼 not_found、usage）
    kit new rule|skill|mcp|agent <名字> [--to 來源]
    kit new mcp [名字] --config <檔案|-> [--to 來源]
    kit sync [--force] [--dry-run | --expect <雜湊>]   （--expect 清單變了：exit 1，錯誤代碼 plan-changed）
    kit run <agent> [--tool codex|omp]
    kit install-tool <程式名> [--min 版本]
    kit install-deps <skill> [npm|pip]
    kit install-deps mcp <名字>
    kit collect <網址> --to 來源 [--path 資料夾] [--allow]
    kit push --to 來源                    （要結果的話加 --json，見上面）

## 把 kit 帶進公司的 git server

    kit export-self <新的資料夾> [--version 0.2.0+gitea.1]

只帶 git 有追蹤的檔案，拿掉 `.github/`、`CHANGELOG*`、`LICENSE*`，加上一份沒有網址的 `INSTALL.md`（第一次用就照 `docs/company.md` 做）。
README 會一起帶過去（它就是使用說明），跟其他檔案一樣要過下面的檢查。
有 GitHub 的字、不該公開的字（`~/.config/agentkit/private-words.txt` 和來源裡的 `private-words.txt`）
或非文字檔就失敗，並刪掉輸出資料夾。成功後把資料夾內容 commit 到公司的 repo，訊息只寫 `kit <版本>`。

## 送內容到 Gitea

寫內容的人（在團隊來源的 clone 裡）：

    kit new skill <名字> [--from 本機資料夾]   新增
    kit update <名字> --from 本機資料夾       更新
    kit check                     送出前檢查
    kit push [--to 來源] [--dry-run]   檢查後開分支、push、在 Gitea 開 PR

收別人寫好的 skill（例如開源專案裡的；公司內只能從 `allowed_hosts` 列的主機收）：

    kit collect <原作者 repo 網址> [--to 來源]   收進來（帶原作者的 LICENSE，記在 third_party.lock）
    kit outdated [--json]                    看原作者有沒有新版
    kit outdated --diff <名字> [--file <檔案>]  看原作者在那個 skill 改了什麼（commit、檔案、差異）
    kit collect <名字>                        再收一次＝整份換成新版
    kit collect --dates [--to 來源]           0.9.0 以前收的，補上原作者那個 commit 的日期（一次就好）

- `third_party.lock` 一行一項，用 TAB 分開：`名字 網址 路徑 分支 commit 授權 收的日期 skip 原作者日期`。`skip` 是外掛的 `--skip`（逗號分開，沒有寫 `-`）；`原作者日期` 是那個 commit 自己的日期（`YYYY-MM-DD`，不知道寫 `-`）。0.9.0 以前的行只到 `收的日期`（skill）或 `skip`（外掛），照樣能用；舊的 kit 讀新的行也照樣能用（多的欄不看）。`kit collect --dates` 補日期時只跟原作者的 repo 要那一個 commit、不下載檔案（`git fetch --depth 1 --filter=blob:none`）；問不到（不在 `collect_sources`、連不到、commit 不在了）就留空，畫面程式改顯示收的日期。

- 可以直接貼瀏覽器上的網址：`https://git.example.org/作者/repo/tree/main/skills/tdd`（GitHub 的 `tree`／`blob`、GitLab 的 `/-/tree/`、Gitea 的 `/src/branch/`）會拆成 repo 網址、`--ref main`、`--path skills/tdd`。
- 沒給 `--path` 時：repo 最外層有 `SKILL.md` 就收它；不然 repo 裡只有一個 `SKILL.md` 就收那個資料夾；有好幾個就列出來讓你用 `--path` 選。
- 只收 `kit.yaml` 的 `collect_sources` 裡的作者。自己的來源（`push: direct`）可以加 `--allow`，收的時候一起把作者加進清單；團隊來源要維護者改清單。
  `kit push` 平常不送 `kit.yaml`；但它只改了 `collect_sources` 時（`--allow` 加的）會一起送。
- 網址的主機要在 `allowed_hosts` 裡（收進來的來源自己有列就看它的，沒列就看所有來源的；都沒列就不限）。`file:///` 是本機的資料夾，不算主機。
- `--look`：只下載來看、什麼都不寫，用 JSON 列出找到的 skill、授權、會執行的檔案（見「給程式讀的介面」）。
  只下載 `kit collect` 真的能收的：主機要在 `allowed_hosts`，作者要在 `collect_sources`，或是自己的來源可以用 `--allow` 加的；團隊來源不在清單的作者，直接說不能收，不下載。
- 沒有 LICENSE 的不收；只收文字檔，不收捷徑、圖片和 `.github/` 這類資料夾。
- 下載的東西照 commit 留 60 分鐘（`~/.config/agentkit/cache/collect`，最後一次用到起算）：`--look` 之後一個一個收、或同一個 repo 收好幾個，只下載一次。原作者那邊有新 commit 就重新下載（先用 `git ls-remote` 問，很快）。

`kit push` 只送改過的 rule、skill、mcp、agent，只 push `kit/...` 分支，不動 main。
來源的 `kit.yaml` 寫 `push: direct`（只有自己用的來源）時，改成直接 commit 到現在的分支、推到它所有的 remote，不開 PR。
不寫就是 `push: pr`。團隊的來源一定要用 `push: pr`。
只有自己、永遠不會公開的來源，`kit.yaml` 可以再寫 `private: true`：`kit check`（所以 `kit push` 也是）就不查這個來源裡不該公開的字
（內容和檔名），它本來就會寫到那些私人的名字。其他檢查照做；`kit export-self` 照查。會公開、或有一天可能公開的來源不要寫。
檢查（`kit check`、`author_domains`、`allowed_hosts`）有一項不過就什麼都不送。
要自動開 PR 就放 Gitea token：環境變數 `KIT_GITEA_TOKEN`，或檔案
`~/.config/agentkit/gitea-token`（`chmod 600`）。沒有 token 時會印出網址讓你自己開。

## 只用核准過的版本（給 root 這類帳號）

有些帳號（例如 root）不應該自動照著來源走：來源是別的帳號可以改的。這種帳號用：

    kit init <來源>... --approvals <核准紀錄的 repo> --signers <allowed_signers 檔>

kit 只會用 `approved.txt` 裡寫的 commit，而且 `approved.txt` 要有對的 ssh 簽章（namespace `agentkit`），
`serial` 不能比上次用的小（不能退回舊的核准）。沒核准的新 commit、被改過的清單都不會用。
`kit self-update` 也只會換到核准的 kit 版本。

核准的人在自己的電腦上（金鑰只放這裡）：

    kit approve <核准紀錄的 clone> <來源的 clone>... --key <ssh 金鑰>
    git -C <核准紀錄的 clone> push

它會列出每個來源從上次核准到現在改了什麼，問你要不要核准，再簽章、commit。
kit 會記住這次用的核准紀錄和金鑰（0.6.8 起），之後只要給來源，加 `--push` 連推一起做：

    kit approve <來源的 clone>... --push
（目前只有 Linux／Mac 版有這個功能。）

看一個帳號現在用的是不是核准的版本（不連網、不改東西）：`kit status --json`，比每個 `commit` 和 `approved`（見「給程式讀的介面」）。

### 只更新 kit 本身時核簽章（`self_update_approvals`）

只想讓 `kit self-update`（和 `install.sh`、`install.ps1`）只裝核准過的 kit，規則、技能的來源照舊跟 git 走的帳號，在 `machine.yaml` 寫這兩行（跟 `approvals`、`signers` 一樣的值，換個名字）：

    self_update_approvals: <核准紀錄的 repo>
    self_update_signers: <allowed_signers 檔>

- 同時有 `approvals:` 時看 `approvals:`（整套都核）。
- kit 的 clone（`~/src/agentkit`）要先有 `origin`（`git -C ~/src/agentkit remote -v` 看得到；沒有就 `remote add origin <kit 的 repo>`）：核准的那一版從那裡抓，沒有的話 `kit self-update` 會停在「沒有 origin」。要裝哪一版由簽過的核准紀錄決定，不看 origin 上最新的是哪個。
- `kit add`、`kit rm`、`kit init`、`kit sync` 重寫 `machine.yaml` 時照原值寫回這兩行。有寫、kit 卻讀不出值（縮排、加引號）時，`kit self-update` 不更新，`kit add`、`kit rm` 這些也不改 `machine.yaml`（重寫會弄丟那一行），都是結束碼 1：修好那一行再試。
- `kit status --json` 在 `approvals` 後面多 `"self_update_approvals"`、`"self_update_signers"`：`machine.yaml` 有其中一行才有，值照寫的（讀不出值是 `null`）。
- 核准模式下 `kit self-update` 把 kit 的 clone（`~/src/agentkit`）切到核准的那個 commit（detached HEAD）。要退回不核簽章的舊版，兩步：先把 `machine.yaml` 換回沒有這兩行的備份、`git -C ~/src/agentkit checkout master`（回到有 upstream 的分支），再用那個 clone 的 `unix/install.sh --rev <舊版>`。只做第二步的話，舊版 kit 不認得這兩行，clone 又停在 detached HEAD 沒有 upstream，之後的 `kit self-update` 會一直停在那一版。

## 測試

    cd rs && cargo test -r --test e2e -- [參數]    在暫時的 HOME 裡跑，不會動到你的設定
    <編好的 e2e.exe> [參數]    （Windows 沒有 cargo 時：CI 就是這樣跑，參數一樣）

測試的 runner 是 `rs/tests/e2e`，`--` 後面的參數照給它；runner 自己找 repo 的根目錄。測試分成一段一段（section：`rs/tests/e2e/sec/*.rs`，段名把 `_` 換成 `-`），每段有自己的暫時 HOME，可以同時跑；不帶參數就是全部，同時跑的數量預設是 CPU 核心數（`-j N` 改）。最後一行一定是 `kit: N passed, M failed`（Windows 版 `kit.ps1: …`，名字照舊：CI 讀這一行），失敗的會寫 `FAIL: [section] 名稱`。

改程式的時候只跑跟改動有關的：

    cd rs && cargo test -r --test e2e -- --changed            跟 master 分岔以來改的（含還沒 commit 的），會說選了哪些、為什麼
    cd rs && cargo test -r --test e2e -- --changed <base>     跟 <base> 比
    cd rs && cargo test -r --test e2e -- context mcp          只跑這幾段（-- --list 看有哪些）

哪些改動對到哪些段寫在 `tests/sections.txt`；對不到的（共用的函式、runner 本身 `rs/tests/e2e/` 底下段以外的檔）就全部跑。全部跑一次留到最後、要送出之前。
