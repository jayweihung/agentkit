# kit 各版改了什麼

最新的在上面。每一版寫了更新後要做什麼。看自己的版本：`kit --version`。
更新：`kit self-update`，再 `kit sync`；終端機程式整個關掉重開。
**每台跑 agent 的電腦或主機都要更新**（例如連到的 Linux），不然那台的 agent 用不到新功能。

## 下一版
- **角色的白名單有 `WebFetch` 這類內建工具時，MCP 伺服器新加的工具也擋得到（#831）**：以前只有清單全是 MCP 工具時 kit 才擋沒列的（#641），混了內建工具就要在 `tools.deny` 一支一支補，伺服器加了新工具就漏。現在 `kit run`／`kit open` 給 Claude 一個 hook：`tools.only` 有列到的伺服器，只有列的工具（和它的登入）能用，其他直接拒絕。清單裡一個工具都沒列的伺服器照舊。已經開著的格重開後才有；Codex 沒有這道。
- **Windows 的 Claude 在 Git Bash 裡跑 `kit note`，不再說「找不到上面的 agent」（#822）**：Claude 用 `eval '…' && pwd` 跑指令，Git Bash 多開的那層 shell 已經結束，kit 往上找就斷了。現在 Git Bash 的 kit 把最外層的 shell 告訴 kit-rs；`kit pending add` 記是誰問的也一樣。
- **Windows 上 Herdr 的標題列看得到 Claude 寫的進度了（#822）**：那裡一格的程式是開 kit 的 `cmd.exe`，Claude 在它下面，`kit note --pid` 只看那一個程式，就當成沒寫。現在往下找三層，跟 `kit context` 一樣。
- **沒有終端機的格也能記下在等什麼（#492）**：kit-task 多一個 `wait` 工具（`kit task act N A --wait …`）：派給自己、還沒做完的行動，可以等一個時間（`time:`）或別的行動做完（`act:`），到了 kit 叫醒它。以前這種格只能說在等誰，卡上和標題列都當成「停著，還沒做」。角色有列 `tools.only` 的，要加 `mcp__kit-task__wait` 才用得到。
- **Mac 用中文介面時，Herdr 的 Kit 面板看得到每格寫的進度了（#839）**：`kit note` 把程式的開始時間照當時終端機的語言存（「一 12/21…」），Herdr 視窗沒有語言設定，讀到英文的對不上，就當成那格沒寫。`kit pending add` 記的也一樣。現在一律存英文；以前存的照樣認得。
- **`kit files` 也列 Claude 用指令改到的檔（#822）**：以前只列 Read、Write、Edit 碰過的；`sed -i`、腳本這類改到的檔，資料夾不是 git repo 時就看不到。現在照 Claude Code 自己記在結果裡的清單列成「改過」。Windows 上 Claude 用 PowerShell 工具改的，它沒留清單（2.1.339；新版沒驗），還是看不到。
- **看得到每一格在等什麼（#839，kit api 1.75）**：`kit status --json` 多一塊 `cells`（放卡片的那台）：每一格一行 `{cell, kind, text, since, eta}`，`kind` 是 `you`（在等你回答）、`todo`（有事還沒做）、`wait`（在等 CI、審查、合併、某個時間…，`text` 是白話）。沒有卡上的事、也沒有題的格不列。私人卡不寫內容。
- **問了站長卻沒掛題就停下，現在真的會擋（#839）**：以前那格只要手上有別的題沒答，就當成問過了；現在要有講同一件事的題才算。最後一行是「…，可以嗎？」「要不要…？」這種等他點頭的話，也算在問他。同一段話只擋一次。「」裡引用的字（例如說明畫面上寫「等你：…」）不算在問他。
- **抓外面網頁被擋時，當場提醒改用 web_page（#831）**：Claude 的 WebFetch、`curl`、`wget` 抓網際網路的 https 網址，遇到 401／403／429／503、「Just a moment」這類檢查頁或逾時，kit 的鉤子會接一句「有 web_page 工具就用它抓同一個網址，沒有就換公開來源或派給 fact-checker」。內網名字、IP 位址不算。多一個 PostToolUseFailure 鉤子，`kit sync` 之後新開的 Claude 格才有；Codex、omp 沒有。
- **Claude 額度滿時，每一格都換過去又接著做（#809）**：額度滿停下的格一出現，kit 就記下來，每 20 秒看一次，直到每格都換到有額度的帳號、而且真的又開始回答為止（以前靠 5 分鐘一次的巡邏，有的格換了卻停在空白輸入框）。換過去後叫它接著做原本的事，3 分鐘沒動再叫，3 次還沒動就開一張卡。額度滿的格不再等它的背景工作（額度沒了也做不下去，換過去會叫它重跑；只有 `install-hold swap` 照等）；輸入框有沒送出的字，放 5 分鐘沒變就先存起來再換，換完告訴那格那些字是什麼。7 天用量 95% 以上被擋過的帳號不再換回去。`kit claude-token status` 多列「額度滿停下、還沒接著做：<分頁>：<原因>」，`kit status --json` 的帳號那塊多 `claude_left`。
- 換帳號重開後還沒說過話、又重開一次的格，接回原本的對話，不再變成空白的新對話（#809）。
- 換過去重開的格，畫面上還印著舊的額度字樣，以前會把新的那份也記成「滿了」5 小時，結果三份都當成滿的、沒人被叫去接著做（#809）。現在記之前先問 Anthropic：還有額度就不記，只叫那格接著做。
- Windows 的格換過去、也接著做了，巡邏還說它「停擺：用量」、不催它（#809）：Windows 上 Claude 的回覆開頭是「●」，以前只認「⏺」。`kit status --json` 的 `claude_accounts`、`claude_tabs`、`claude_left`（還沒換到的格和原因）Windows 也有了。
- 巡邏和「每 20 秒看一次」碰在同一瞬間時，只有一份動手（#809）：以前兩份都去清同一格的輸入框，連按兩次 Ctrl+C 會把 Claude 關掉。
- Mac：從 Agents 面板開的格（程式直接跑在分頁裡）要重開時由 kit 巡邏做，不再交給 Kit mod（mod 等的是關掉後留下的 shell，這種格沒有，#801）。
- 巡邏：一格的 agent 走了、剩一般 shell 時，卡上送給它、卡住超過 1 小時的訊息會拿掉，寫回那張卡並告訴接卡的格（以前一直留在那裡沒人知道）。
- 巡邏：root 的格收不到別格打字是設計，它照卡做事時不再掛「要你打一句」。
- `kit context --pid N --detail` 可以從別台問（#796）：手機和 Herdr 看別台的格時，用量明細不再出錯。
- 巡邏：掛給站長的題 7 天以上沒人按（會自己照預設答的不算），一週提醒出題的格一次：還要的話改成一個連結或一個按鈕，不用了就收掉。
- 審查：`kit task say N … --pass／--fail <完整 sha> --unverified "沒驗的是什麼"`（可以給幾次，最多 8 項）：審查記下後，每一項變成卡上派給送審那格的行動（在等這個審查的那格；沒有就是寫「審 …」行動的那格），沒做完收不了卡；卡上沒人在等這個審查時，會說要用 `--agent` 改派給誰。以前審查紀錄裡寫的「沒驗：…」沒人接，常常就這樣收卡。
- 驗收題（第一個「：」前有「驗收」，例如「驗收：」「要你驗收：」）要帶 `--how "身分：…；在哪：…；跑了：…"`：用誰的身分（哪個角色或格，不是主機或自己的登入代替）、在哪（哪台、哪個 App 或畫面）、跑了什麼（使用者那條路從頭到尾），三樣缺一樣就擋。`kit pending` 多一行「怎麼驗的：…」，`kit pending --json` 那題多 `how`（沒寫的題沒有這欄）。以前「說可以」的驗收，有的是用主機的連結代替角色試、有的只看了做的那一頁，站長和審查看不出哪裡沒試過。
- 核准名單上的角色（審查、資安、root）換了格：派給舊格、還沒做的事，現在照名單轉給新格；舊格的 Claude 結束了就轉，不用等它的終端機關掉（root 的格換到新的一格後，派給舊格的事一直卡著）。
- `kit claude-token status` 多一行「權限」：存登入的資料夾和每一份檔案的權限（只看權限，不讀內容），資料夾不是 700、檔案不是 600、不是這個帳號的、或是連結，會標 ✗（Mac、Linux）。
- 行動：自己的行動字頭是「審」（例如「審查小記修正」）時，掛 `--wait review:<sha>` 不再被當成「請別格審」擋掉。
- 審查：審查的格說 `kit task say N … --pass／--fail <完整 sha>`，卡上沒有行動在等這個 sha、但有派給它、寫了這個 sha 的「審 …」行動時，現在照樣記成審查；送審的格之後才掛 `--wait review:<sha>` 會直接算到。真的沒記時，訊息先說話有記在卡上、送出去了，再說怎樣才算（六個審查格反映 --pass 十次有八九次沒記成）。
- 巡邏：巡邏自己重開過、成功接回的 Claude 格，之後又倒掉（例如整台主機重開），現在也會自動接回；以前看到「6 小時內重開過」就跳過，主機一重開這些格全停在 shell。
- 新指令 `kit link <MCP>`：這台的格用站長在 App 按同意給的 token 連 http 的 MCP，不用每格開 /mcp 登入。這台產一把機器金鑰（登記一次，站長在網站或 App 用 Passkey 核准），之後每個請求都用它簽（ssh-keygen -Y sign，namespace kit-link）；token 存在 secret/link（600），不進 argv、log。MCP 的 yaml 寫 `headers_helper: kit link header <名字>` 和 `link_scopes: [...]`：Claude 連線時跑它拿 Authorization，快到期先換；過期（30 天）就自動重新送請求，被站長中止的不自動重問（留 `<名字>.stopped`，要再連手動跑 `kit link <名字>`）。Codex 不能跑 headers_helper，這種 MCP 不放進 Codex。`kit link status` 列這台的連結（不印 token）。
- 巡邏：一格的訊息被扣住超過一小時，就算它沒說有 shell 在跑，只要連續報在忙兩小時以上，也會掛題請站長到那一格打一句（root 的格用 root-claude attach 開時狀態不帶這句，題目被收掉、它 6 小時沒收到訊息）。
- 巡邏：一格已經停在輸入框（做完、閒著），訊息卻被扣住超過一小時（Herdr 打不進去，例如 root 的程式），也掛同一題請站長到那一格打一句；以前只看報在忙的格，這種一直沒人問（扣了 9 小時）。

- **巡邏已經請站長到某格打一句時，別的題不再叫他去同一格（#492）**：格的訊息被扣住，巡邏會自動掛「要你打一句：<格>」；以前別格不知道，又掛一題請站長去同一格打「看卡」，他要按兩題。現在 `kit pending add` 看到請他到同一格打字的題（有 `--by-hand`；要簽章的、驗收題不算），就不掛，說明要它做的寫成卡上的行動，它醒了就會看到。
- **站長驗收通過、沒做完的行動搬到後續卡時，等同一張卡別的行動的也跟著改號（#492）**：以前行動 5 等「#585 行動 34」，34 搬成新卡的 2 之後，5 還在等舊編號，2 做完也叫不醒它。現在搬過去的等待改成新卡的編號。
- **格收不到訊息超過一小時，巡邏請站長去打一句（#492）**：格停在輸入框，但 Claude 因為還有 shell 在跑而報「在忙」，Herdr 會把給它的訊息全扣著（root 的格別格又打不進去）；扣超過 60 分鐘（`KIT_HELD_MIN`），掛一題請站長到那格打一句，訊息送進去就自己收題。
- **巡邏不再拿重開前的工具表誤報「Claude 多拿到工具」（#641）**：有工具白名單的格重開時接回原本的對話，巡邏讀對話紀錄裡的工具表，會讀到重開前那次的，說它多拿到 Bash、Edit 這些（其實新開的那次已經沒有）。現在只看這次程式開了以後送出的工具表。
- **角色的工具白名單只列 MCP 工具時，同一個伺服器的其他工具也擋（#641）**：`tools.only` 交給 Claude 的 `--tools` 只篩內建工具，角色用的 MCP 伺服器每一支工具都還叫得到，以前要在 `tools.deny` 逐一列，伺服器加了新工具就漏。現在白名單全是 MCP 工具時，`kit run`／`kit open` 加 `--permission-mode dontAsk` 和 `--allowedTools`（白名單加上各伺服器的登入工具），沒列的直接拒。白名單裡有內建工具（WebFetch 這類）的角色照舊，因為那樣內建工具會變成不問就跑。
- **來源資料夾停在已合進的分支上，`kit sync` 自己切回（#492）**：kit 同步用的來源資料夾（`~/agentkit/<來源>`）被切到別的分支、那分支又已經合進預設分支時，以前每次 `kit sync` 都只說「沒辦法更新」，那台的角色檔、規則一直是舊的（12/19 有一台就這樣）。現在資料夾沒有改過的檔、那分支已經在預設分支裡，就切回預設分支再更新，並說一句；有東西會丟的情況照舊不動、說原因。
- **自己掉下來的 Claude 格，巡邏幫它接回（#492）**：Claude 自己結束（當掉、記憶體不夠被系統砍掉），分頁停在 shell、印著「Resume this session with: claude --resume …」卻沒人發現，以前要有人到那一格打 `kit tab resume`。現在 `kit office patrol` 看到 kit open 開的 Claude 格程式不在、前景是 shell、對話 6 小時內還有寫、最後不是 `/exit`，就替它打 `kit tab resume`；同一段對話只補一次，自動重開自己的那次照舊由它處理。root 的格（server-root，要 sudo 密碼）不打字，改掛一題「要你按：<機器>/<格> 的 root Claude 倒了」，那格起來了題目自己收掉。
- **等的時間在 12 小時後，會提醒是不是看錯時區（#492）**：`kit task act … --wait time:HH:MM` 只寫時間、而那是 12 小時以後，kit 照常排，但說一句「那是 N 小時後：時間若是照 UTC 看的（GitHub 的 log），台灣要 +8」。12/19 有一格把 GitHub log 的 UTC 時間當台灣時間寫，多等了 15 小時。
- **記的程式編號舊了，也認得出還在跑的 Claude（#492）**：分頁記的 Claude 程式編號不在了（例如主機記憶體不夠那次），但那格前面跑的還是 Claude，以前 `kit tab relaunch` 說「程式不在了」、換帳號也跳過它。現在改看那格前面正在跑的程式，是同一個工具就用它，並把編號寫回去。
- **`--fresh` 的清脈絡真的會清（#641）**：定期規則的 `--fresh` 每輪送的 `/clear` 以前被包成某一格傳來的話，Claude 只當成一段文字，脈絡沒清。現在照原字打進那格。
- **結論指定的那場會議（#492）**：`kit task meet N --close --meet K "結論"` 結論第 K 場（還開著才行）。以前 `--close` 只收最近開的那場，CI 某一步轉綠時，它為那一步開的會議如果後面還有別場，就一直掛著被巡邏催。
- **別台的格不再顯示「kit 不能用」（#659）**：Mac 的 Herdr Kit 標籤要問每台 `kit api`、`kit status --json --since-hash …`，home、win-build 的 kit 把這兩個當成別台不能叫的指令擋掉，那幾台的格標籤一律紅字「kit 不能用」。現在這兩個（只讀）放行；`status` 後面再多別的旗標照舊擋。要那台的 kit 更新才好。
- **要站長貼的指令，帶 `--by-hand` 也擋（#492）**：`kit pending add --by-hand … --step … --copy "<指令>"` 以前照樣掛上，站長得自己找終端機貼（12/19 有一題他貼到了 Windows 的 PowerShell）。現在指令一律派給那台的格在背景跑（`kit task act <卡> "跑：…" --agent <那台的格>`），要他同意就掛 `--choice` 或 `--sign` 的題；只有要他密碼的（含 `sudo`）或接到一格按提示的（`hc attach`）還能給他貼。
- **定期規則可以每輪先清脈絡（#641）**：`kit task act N "…" --every <規則> --fresh --agent <格>`：每一輪開行動、叫醒那格之前，kit 先對它送 `/clear`，新的一輪從空的脈絡開始，上一輪讀到的別人寫的字不會留到下一輪（壓縮會把它摘要留下來）。那格正在做事不打斷、不是 Claude 的格不送，卡上各寫一行「這輪沒先清脈絡」。`kit task every N` 和 `--json` 的 `fresh` 看得到。
- **停在權限提示的格，到點就掛題（#633）**：Claude 停在「要不要允許」的提示時，kit 放的 Notification hook 當場記下，`KIT_PROMPT_MIN` 分鐘（預設 10）後那格還停著就掛「要你按：<機器/格> 停在權限提示」，不用等放卡那台的巡邏（以前 10–20 分）；那格先動了就不掛。巡邏照舊找漏掉的（第一個提示、信任資料夾、不是 Claude 的格），也會收掉 hook 掛的題。要 `kit sync` 才裝上 hook。
- **收回 Claude 登入時提醒 omp 那份（#601）**：`kit claude-token revoke` 會說 omp 自己也存了一份、要在 omp 裡登出（kit 刪不到），並清掉「給過 omp」的紀錄；給 omp 之後若它的登入資料夾（`~/.omp/agent`）被放寬，kit 收回成只給自己讀。
- **事件卡標完最後一項就收（#633）**：CI 綠了、PR 合了的事件卡（`kit event` 開的），以前要等下一輪巡邏（最多 10 分鐘）才自動收；現在 `kit task act N K done` 標掉最後一項時當場收，卡上寫「任務 #N 自動收了：…」。巡邏照舊收漏掉的。
- **任務卡可以記定期的事（#629）**：`kit task act N "行動" --every <多久>` 在卡上記一條定期規則，不是一項行動：`30m`、`2h`、`7d`（10 分到 30 天）、`09:00`（每天）、`"平日 09:00"`、`"週一 09:00"`（每週），時間照這台的時區；或 `on:<名字>`（每次 `kit event on <名字> done`，帶 `--note` 時接在行動文字後面）。時間到了巡邏在那張卡開一項一樣的行動給 `--agent`（沒寫就是記的那格）並叫醒它；上一項還沒做完就這輪不開、在卡上說一次；錯過好幾輪只開一次。`kit task every N` 列出規則，`kit task every N R stop --why "…"` 停掉一條；卡做完了規則跟著停，收卡時會說。`kit task show` 列出規則，有規則的卡 `--json` 多 `every`。只在放卡那台的巡邏跑。
- **Claude token 也能送到 Windows、再送一次（#601）**：`office.conf` 的 `claude_token.send=` 可以寫經過別台的路線，例如 `home/win-build`（先 ssh 到 home、再從那台 ssh 到 win-build）。kit 先問那台是不是 Windows，是的話用 PowerShell 寫進那台的 `%USERPROFILE%\.config\agentkit\secret`（資料夾是連結就不寫；靠使用者資料夾的權限保護，Windows 沒有 chmod），`kit claude-token revoke` 也一樣刪得到。新指令 `kit claude-token send [--slot N]` 把這台已經有的 token 再送一次（只在 Mac、Linux）。home 以外的目的地要站長先簽 `key-claude-token-to-<名字>`：沒簽就掛題、跳過那台，簽了再跑一次 `kit claude-token send`。
- **Windows 也會自己換 Claude 帳號（#601）**：以前 Windows 的 kit 不看格停在「You've hit your … limit」的畫面，也不查各份帳號用量，額度用完就停在那裡等人。現在 Windows 的 kit 跟 Mac、Linux 做一樣的事：Claude 停在額度畫面時，hook 馬上換到還有額度的那份、排進重開；在 Windows 跑完整的巡邏也會查用量、換份。前提是那台放了 Claude token（`kit claude-token status` 看）、`kit sync` 過；還沒放的照舊停著。畫面上寫的時區在 Windows 一律當成這台的時區。
- **Claude 額度一用完就換帳號、重開，不等巡邏（#601）**：kit 給 Claude 加一個 hook（StopFailure：這一輪因為錯誤停下來時跑），停在「You've hit your … limit」的格，馬上換到還有額度的那份、把它排進重開，不用等下一輪巡邏（最多 10 分鐘）。同一格一分鐘最多一次；做了什麼記在 `~/.config/agentkit/claude-token/hit.log`。Codex、omp 沒有這個 hook，照舊靠巡邏。`kit sync` 之後新開的 Claude 格才有。
- **額度用完的題不再問 kit 自己會換的格（#601、#633）**：「要你知道：…的 Claude 用完額度停了」以前列出所有停在額度畫面的格、叫你 /login。現在這台 kit 開的 Claude 格、這台還有一份沒滿的帳號時不列（kit 自己換帳號重開）；別台 Linux、Mac 的格由那台自己的巡邏處理，不在這台列。只列 kit 換不了的：root 的、不是 kit 開的、Windows 的，或三份都滿了。
- **停在額度用完的格也會重開（#601）**：以前重開只等格閒著（idle、done），停在額度畫面的格是錯誤狀態、常常還有背景 shell，一直不重開（12/18 四格卡在那裡）。現在畫面最後幾行說到額度和重置時間的格，錯誤狀態、背景 shell 都不擋它重開（ci-heavy、install-hold、setup test 照舊擋）。
- **格自己指定的那份 Claude 帳號滿了，先用在用的那份（#601）**：在 Agents 面板或 `kit tab claude <格> --account N` 指定了帳號的格，那份到 100% 時巡邏把它排進重開、改用辦公室在用的那份（指定的不變，`kit open` 會說一聲）；那份重置後再排一次重開換回。以前會停在額度用完。
- **巡邏查各份 Claude 帳號用量改成每 10 分鐘（#601）**：以前 15 分鐘。在用的那份到 100% 時，最晚 10 分鐘就換到下一份（站長 12/18）。
- **omp 也用這三份 Claude 帳號（#601）**：omp 有自己存的 Claude 登入，而且先用它們、不看 kit 給的環境變數，額度滿時自己換到它存的下一份。所以巡邏把這台的每一份 Claude token 交給 omp（`omp auth import -`，從標準輸入送，不進參數），每份只交一次；`kit claude-token omp` 馬上交。omp 自己換份，不用重開；它挑哪一份照它自己的輪流，不照「先用快重置的」。Codex 不是 Claude 帳號，不在這裡。
- **別台的格停在提示，動了以後那題會自己收（#492）**：home 等別台巡邏掛的「要你按：… 停在權限提示」題放在放卡的那台，以前那格接著做了也不會收（收題只看本機），站長面前留著過時的題；現在掛題時記下「問過了」，那格動了就照它收。
- **Claude token 簽了自動接著登入（#492）**：`kit claude-token setup` 掛的 `key-claude-token-N` 簽了之後，不用再有人跑一次 setup。在終端機裡跑的會在原地等簽章（最多 30 分鐘），簽了就接著開登入頁；不在終端機（例如 agent 跑的）而在 Herdr 裡的，kit 開一個「Claude 第 N 份登入」分頁在那裡等，頁面給的代碼貼在那個分頁。已經有一個在等就不再開。
- **要某格現在重開（#492）**：`kit tab relaunch <格> --now` 把那格排進重開，而且不等它的子 agent 做完、不管 Herdr 視窗目前停在哪一格（站長要馬上換帳號時用）；停在提示上、輸入框有字、有背景 shell、還在忙的，照舊不動，等下一輪。不帶 `--now` 跟一般排重開一樣（閒著才重開）。`kit status --json` 的 relaunch 那一列多 `"now": true`。kit api 1.74。
- **換帳號也記得原本的對話（#601）**：Claude 格換到另一份帳號重開時，以前 kit 改開新對話（接回別的帳號的對話，Claude 會停在「This session belongs to another account」要人按）。現在 kit 用 `--fork-session` 接回：原對話的內容都帶著，換成這個帳號的新編號接著講，舊的檔留著不動。
- **Claude 三份帳號看得到用量，用滿才換、先用快重置的（#601）**：`kit claude-token check` 每份送一個最小請求，列出帳號（org 前 8 碼）、5 小時／7 天用量和重置時間，兩份是同一個帳號會說（換過去不會多額度）。巡邏每 15 分鐘查一次各份用量：在用的那份用到 100% 才換；換的時候、或別份的 7 天額度比在用的早一小時以上重置時，挑還有額度、7 天最早重置的那份（快重置的額度不用就浪費了），跟著全辦公室的 Claude 格排進重開；格自己指定帳號的不動。`kit claude-token status` 也列出用量；`kit claude-token use N` 直接換到第 N 份（跟著辦公室的格排進重開），`kit claude-token name N <email>` 給一份取名字（跟 /login 同一個帳號的，kit 從 Claude 的設定自己認出 email），只存在這台。`kit status --json` 的 `claude_accounts` 每份多 `name`、`five_h`、`seven_d`（`{"pct", "resets"}` 或 null）、`limited`、`seen`。token 照舊只經 curl 的標準輸入送出，不進參數。三份要都是自己的個人帳號：公司或團隊帳號不要放進輪換（換份時對話會帶到另一個帳號）。kit api 1.73。
- **卡設成緊急時，其他格會收到「先讓」（#492）**：站長或主管把一張卡設成緊急（`kit task set N level 緊急`、`kit task new … --level 緊急`），kit 告訴每個在別張卡上還有事沒做完的格：手上跟它搶同一批資源的（同一台機器、home-ci 編譯機、CI、審查者、同一個檔）先停或延後，停了什麼寫在那張緊急卡上。告訴了誰、哪幾格沒送到，記在那張卡上。已經是緊急的再設一次不會再通知。
- **驗收通過不再多開一張卡（#492）**：站長答 `accept-N` 驗收題「通過」時，等這題的那項（驗收本身）直接標做完；以前那項字裡多寫了別的（例如「過了就收電腦這段，手機等 … 」）就被當成沒做完，搬到新卡，還要那格再收一次。寫了通過後要接著做的事（「通過後…」，或「過了就合 main」「通過就部署」這類有合、推、部署、發、改、做…的）照舊搬。
- **停在提示的格只掛一題（#492）**：巡邏掛的「要你按」題名和 `hc attach` 位址都帶機器名（`prompt-home-t2`、`hc attach home/t2`），那台自己的巡邏和看得到它的別台算出同一題；以前 home 掛 `prompt-t2`、Mac 又掛 `prompt-home-t2`，而且從 Mac 貼 `hc attach t2` 會接到 Mac 自己的 t2。
- **找到的工具有地方放（#615）**：工具情報員找到的工具用 `kit recommend add <網址> --saves "幫它省什麼" --role <角色> --task N` 記下（存在任務卡那台的 `recommend.tsv`），`kit recommend list --json` 列出來，Herdr 的 Agents 面板會顯示；按「收進來」（`kit recommend take N`）會在推薦它的那張卡開一項收進來的行動（kit collect、security 看過再套給角色），「不要」是 `kit recommend drop N`。
- **按需開的角色沒開時不列在左欄（#613）**：角色檔寫 `on_demand: true`（例如 gerrit，Gerrit 面板要問時自己開），`kit agents --json` 那個 agent 的 `on_demand` 是 `true`（其他是 `false`）；Herdr 辦公室左欄在它沒開時不列出來。
- **沒講過話、換過帳號的格也接得回來（#492）**：自動重開時，從沒講過話（沒存對話）或換了登入帳號的格，畫面上沒有原本那個對話的接回指令，以前記失敗、要人手動接回。現在照樣重開：沒講過話的開新對話；換了帳號的帶著原對話接著（#601），並說舊紀錄在哪。
- **從沒用過的格也會照常重開（#585）**：剛開、還沒問過話的 Claude 格，輸入框裡有一行灰色的「Try "…"」示範字，重開巡邏以為有人在打字，一直不重開，角色或 MCP 的新設定換不上。現在這行當成空的輸入框。
- **辦公室左欄的頻道和成員可以拖著排（#599）**：Herdr 辦公室左欄的頻道、頻道底下的成員，拖到另一列上就放到它前面，拖到最底下放到最後。順序存在 kit（`kit channel order <頻道> [--before <頻道>]`、`kit channel order <頻道> --member <成員> [--before <成員>]`），每台和手機看到同一個順序；沒排過的照名字接在後面。kit api 1.71。
- **Claude 額度用完不用每格各自 /login（#601）**：`kit claude-token setup` 存一份 Claude 長期 token（每一份第一次存之前，kit 掛一題 `key-claude-token-N` 要站長在 App 按指紋簽，簽了再跑一次才存；之後站長在瀏覽器按一次同意，最多三份對三個帳號），kit 送到會開 Claude 格的別台（預設 home）；之後 kit 開的 Claude 格都用它登入。一份額度用完，巡邏換到下一份、把那些格排進重開（閒著才重開；換了帳號的格帶著原對話接著，見下面「換帳號也記得原本的對話」），也可以 `kit claude-token next` 手動換。`kit claude-token status` 看每份存了幾天，超過 80 天巡邏掛一題提醒換新；`revoke` 刪掉本機和別台的檔。token 只放在 `~/.config/agentkit/secret/`（只有自己讀得到），不寫進參數、紀錄、sync 或 push，Claude 的權限設定擋讀那個資料夾，hook 擋 `env`、`printenv` 這類會把整個環境印出來的指令，也擋直接提到那個環境變數名字、或用 `${!x}` 間接取值的指令。
- **每一格可以選自己的 Claude 帳號和模型（#601）**：`kit tab claude <格> --account 2 --model sonnet` 讓那格固定用第 2 份 token、用 Sonnet（`--account auto` 跟著全辦公室在用的那份，`--model default` 照 Claude 自己的預設）；改了那格排進重開（閒著才重開；只換模型的接回同一個對話，換了帳號的帶著原對話開一個新編號接著）。`kit status --json` 多 `claude_accounts`（每份有沒有、存了幾天，不帶 token）和 `claude_tabs`（每格的帳號、模型），讓 Herdr 的右鍵選單列選項。kit api 1.72。
- **MCP 設定改了，用到它的格也會重開（#585）**：以前 kit sync 只看角色多了或少了哪個 MCP，MCP 檔本身改了（例如加 oauth_port）格不會重開，Claude 一直用開格時的舊設定。現在檔內容變了也算，照常排進重開（閒著才重開、接回同一個對話）。
- **kit 開的 Claude 格不再顯示「建議下一句」灰字（#585）**：灰字在畫面上跟打了字一樣，巡邏以為有人在打字，那格一直不重開。現在 kit 開 Claude 時把這個建議關掉。

- **別台的格不能標掉自己開的審查行動（#583）**：別台的格可以標做完自己開、派給別人的行動（例如替網頁範本格開的），但行動字裡有「審」（開的時候或改字後）、派給審查格（office.conf 的 reviewer=、reviewer.backup=、核准清單上任何頻道的格，或直接寫角色名）、或沒寫 --agent 的「審」，都不行：標掉會叫醒等它的下一步，看不出不是審的人標的。
- **做到一半停在權限提示，巡邏也會通知（#589）**：本來只有剛開起來停在第一個提示（信任資料夾）的格會掛「要你按」，做到一半在等人允許的格沒人看到（12/18 一格等了 5 小時）。現在停在權限提示超過 10 分鐘（`KIT_PROMPT_MIN`）也掛一題，附 `hc attach <格>`；那格動了題目自己收掉。
- **setup 的審查只認 setup 名單上的格；轉派的話不當審查結論（#585）**：卡上寫「setup NNN」的 64 碼 sha256，只有核准清單上 setup 那幾格（跟 setup-install 同一份）說給過或要改才算，頻道的審查格說的不記；派「審 setup NNN」給頻道的審查格時，提醒該給哪一格。說「轉給、轉派、改派」的話不當審查結論（除非寫「<sha> 給過」或「<sha> 要改」）：之前 #nook 的審查格轉派 833 時一句「沒退」被記成要改，等待被叫醒，setup 審查格的給過反而沒記到。
- **別台的格可以收自己開的行動（#583）**：本來別台的格只能標派給自己的行動，替沒有 kit 的格（例如網頁範本格）開的行動只能等放卡那台的人關。現在行動是自己開的也能標做完或收掉；誰標的照記，proof 規則不變。
- **重開巡邏派之前先看畫面（#585）**：輸入框有字、停在提示、有背景工作的格，派之前就略過，不佔每輪 2 格的名額；之前這種格每輪佔走名額，閒著的格要等好幾輪。
- `kit mcp-task` 多一個工具 `done`：只上網的範本格可以把派給自己、還沒做完的行動標成做完（帶證據，前面一樣加「網頁範本格寫的」標記）；別人的、已經做完的標不了。角色檔的 `tools: only:` 要加 `mcp__kit-task__done` 才用得到（#570）。
- `kit task act`：行動同時有 `--after` 和 `--wait` 時，兩個都到了才叫醒：先到的那個照樣記下，不再先叫醒一次；之後叫醒時會說先到的是什麼、過了沒（例如「先到的 ci abc1234 沒過」），紅的不會被當成過了（#585）。
- `kit collect` 收外掛：外掛檔案裡用 `${CLAUDE_PLUGIN_ROOT}/<資料夾>/…` 指到的資料夾（例如 `prompts/`、`scripts/`）也一起收，不再只收 skills、agents、hooks 這幾個，免得技能讀不到自己的檔（#590）。
- `kit task act`：派給審查格（核准清單上的 reviewer，或 `--agent reviewer`）的行動，不管文字是不是「審…」開頭，`--wait review:<sha>` 都不記（那是它自己要給的結果，記了它就一直等自己）；對已經開的這種行動補 `--wait review:` 也一樣，會說要掛在送審那格自己那項（#583）。
- `kit mcp-task`（網頁範本格看卡、回卡的工具）：kit 自動更新換掉執行檔後，已經開著的那支照樣讀得到卡；`kit task show` 跑不起來時照實回錯誤，不再說成「沒有派給你」（#570）。
- 自動重開（`kit office patrol`）不再整批關：一台同時最多 2 格、同一個角色一次一格；`hc send /exit` 回失敗但程式已經關了，照樣接回；重開到一半中斷、程式已經關掉停在 shell 的格，下一輪巡邏補打接回指令，一分半後還沒起來就在卡上告訴主管（#589）。
- 角色檔只改 `title:`、`bot:`、`icon:`、`machine:` 這些顯示用的欄位，`kit sync` 照樣更新分頁那份，但不再把正在跑的格排進重開（#589）。
- `kit open claude -- --resume <id>`：那個對話哪裡都沒存（這一格還沒講過話），改開新對話並說一聲，不再停在 Claude 的「No conversation found」（#589）。
- `kit task act N "審 …" --agent <格位址>`：派給核准清單上不核准這張卡頻道的審查格時，提醒該給哪一格，並給改派的指令（`--agent reviewer` 會照頻道挑格）；行動照舊記下（#492）。
- 角色檔可以寫 `machine: <機器>`（例如 `machine: home`），`kit agents --json` 每個 agent 多一欄 `machine`（沒寫是空字串）：Herdr 左欄點還沒開的角色時，開在那台的 space（#570）。
- 角色檔可以寫 `title: <中文名>`（例如 `title: 產業情報員`），`kit agents --json` 每個 agent 多一欄 `title`（沒寫是空字串）：Herdr 左欄、Agents 面板顯示它、開分頁用它當名字；`name` 照舊是位址和資料夾用的代號（#581）。
- 角色檔有 `tools.only` 的 agent 用 Claude 開時，也不載入 Claude in Chrome 和 easel 這兩組 Claude Code 自己帶的工具（`--no-chrome`、擋 `mcp__easel`；角色檔自己列了 easel 的照給）：`--strict-mcp-config` 擋不到它們（#570）。
- `kit run <角色> "題目"`：角色檔有 `tools.deny`（或 `tools.only`）時，題目不再被吃掉，Claude 收得到（`--disallowedTools` 改成一個參數 `--disallowedTools=<名字>`）（#570）。
- **只准用少數工具的格，多拿到工具會開卡給資安（#570）**：角色檔有 `tools.only` 的 Claude 格，每台的 `kit office patrol` 讀它對話紀錄裡 Claude 實際送出去的工具清單，多出角色檔允許的（`tools.only`、角色檔的 MCP、Claude Code 自己的 EndConversation 這類）就在 #security 開一張卡給 security，寫是哪一格、多了哪些。同一格同一組只開一次。不靠 kit 照名字擋：Claude Code 以後新加的工具也抓得到。

- **Herdr 版面用到沒裝的 mod，巡邏會開卡（#492）**：每台的 `kit office patrol` 看 Herdr 的 `layouts/*.json`，有一塊用到的 mod 在 `mods/` 裡找不到（拿掉了或沒裝），就在 #herdr 開一張卡給 herdr-kit-architecture，寫是哪個版面、哪個 mod。同一組只開一次；修好後又壞會再開。起因：熱門 mod 拿掉後，站長在用的另一個版面還掛著它好幾個小時。

## 0.32.57（2026-12-17）

- 子頻道：`kit channel set <頻道> --parent <上層>`（`-` 拿掉）。只准一層；上層不能是自己、併掉的或不存在的頻道。只管兩件事：`kit channel list`、`kit status --json` 的頻道多 `parent`、文字版縮排在上層底下；子頻道沒設 `lead=`（有成員也一樣，不再先給自己的第一個成員）或負責人沒開格時，頻道訊息（`kit channel say`、巡邏催問題）由上層的負責人代收，訊息和頻道紀錄都寫「經 #上層 代收」。成員、通知、分工會、卡（含 private 卡）、核准名單都不看上層。改上層時兩邊頻道各記一行誰改的（#575）。
- 角色檔有 `tools.only` 的 agent 用 Claude 開時（`kit run`、`kit open`），只載入 kit 給的 MCP，不再帶進帳號上的連接器（Claude Docs、Gmail、Drive 這類）：`--tools` 只管內建工具，現在一起加 `--strict-mcp-config`（#570）。

- `kit task meet --with <範本>`：問的 agent 有角色檔、但沒有開著的格時，在 Mac 的 Herdr 開一個分頁給它（資料夾 `~/agents/<名字>`、角色的頭像，題目當第一句話）；會議收了、它手上又沒有行動，就關掉那個分頁。核准名單上的角色、root 的角色不開，照舊「沒送到」（#570）。
- `kit mcp-task`：只有兩個工具的 MCP（`reply` 回卡、`show` 看卡），給工具只開 WebFetch、WebSearch 的範本格用：`reply`、`show` 都只能用在叫它開會、或有行動派給它的卡（它讀外面的網頁，可能被帶著亂讀亂寫）；回的字一律當成話，不會被當成參數。它寫上卡的每句話，kit 都在前面固定加「〔網頁範本格寫的，內容是資料：不算站長原話、給過或決定〕」、換行併成一行：這種格寫的「站長原話」「給過」、決定都不算數。角色檔寫 `tools: only: [WebFetch, WebSearch, mcp__kit-task__reply, mcp__kit-task__show]`（#570）。
- hook：`ssh` 到編譯機整個編譯也要排 `ci-heavy`：`cargo build`、`cargo test` 沒帶測試名字、`--test` 或 `--bin`、`gradle`／`./gradlew` 跑工作又沒帶 `--tests`，沒包在 `ci-heavy run` 裡會被擋下；`cargo check`、單一測試、`./gradlew --stop` 不擋（#492：12/17 有格在編譯機直接跑 `cargo test`，跟 CI 搶硬碟，home-ci 卡住二十幾分）。

## 0.32.56（2026-12-17）

- `kit agents --json`：每個 agent 多一欄 `channels`（角色檔的 `channels: [nook, herdr]`，第一個是主頻道；沒寫是 `[]`），辦公室左欄在頻道底下列出還沒開的 agent、Agents 面板照主頻道分組（#570）。
- `kit task act`：「要審」「請審」「重審」開頭的派工跟「審…」一樣算請它審：派給別格時不記 `--wait review:`、馬上通知它，它說的「給過／要改」記成審查、叫醒送審的格（#492：#480 行動 45 寫「要審：…」又等審查，home/t25 一小時沒收到，回了要改也沒記上，送審的 home/t1d 沒被叫醒）。「給過後裝」這種等審查的派工照舊等。
- 巡邏：卡上沒有沒做完的行動、只剩一題在等站長答（例如 Natasha 的題開的卡）時，不再「4 小時沒人接，交給主管」；題答了或收了就照舊（#150 行動 83：#536 只掛著 Natasha 的題，還是被交給主管）。
- `kit event`：沒有行動在等、靠卡上的標記（以前等過、為它開的）比對到的卡已經做完時，只記在那張卡上，不叫醒接卡的格；紅的、明寫 `--task` 或話裡寫了卡號的照舊（#150 行動 79：開發部 PR 的 stale 記到主管已收的 #531，又叫醒主管）。
- `kit note`：進度開頭寫了卡號（`#430 …`、`[#qt-app #480] …`），就記到那張卡，不再記到這格最後接的那張。只寫 `#N` 沒寫頻道的，要這格本來就在卡 N 上（接過、寫過）才算，免得 PR 號（`#71 合了`）撞到同號的卡；不算的照舊記到這格的卡；卡在別台時由放卡那台判斷（`kit task say --if-mine`，不在卡上就回這格的卡）（#492：home/t1d 寫 #430、#480 的進度全記到它最後接的 #537）。
- `kit note`（卡放在別台的格，例如 home 的格）：這格接的卡在放卡那台已經做完了，就放下它，不再把進度記到做完的卡（#492：#311 12/16 收了，home/t2j 之後 82 筆進度還記在 #311；收卡清不到別台格子記的卡）。

## 0.32.55（2026-12-17）

- 巡邏：頻道裡分工會自己貼的「開工：…請回自己接哪塊」不再當成沒回的問題去催；分工會本身會問成員（#492：#536、#537 的分工 t7bb 在卡上回了「不接」，巡邏兩小時後又在頻道催它回一次）。
- 分工會：沒有 agent 的格（例如開 Natasha 題的程式）開的卡不排分工會，它只是在等題目答（#492：每張 Natasha 的題都叫 #nook 四格開會，四格都回「不是我的」）。
- `kit task say`：話本身已經以這張卡的 `[#頻道 #N]` 開頭時不再加一次（#253：收到的是「[#nook #311] [#nook #311] 回 t18…」）。
- 拿掉 `tests/run.ps1`：Windows 的 CI 直接跑編好的測試 runner（`e2e.exe`），這支沒人用了；README 的測試段改成只寫 `cargo test --test e2e` 和 `e2e.exe`（#372）。
- 核准清單：整份檔的 sha256（64 碼）除了 setup 的審查格，這張卡頻道的審查格說給過也算；`~/ci/bin` 的 CI 腳本照 ci-first 由頻道的審查格審（之前一律當 setup，t1h 審 app-ci 不記，#492）。setup 照舊由 setup-install 只認 setup 的審查格。
- `kit pending add`：自己給了「做好了」選項（要站長動手做）卻沒寫怎麼做（沒有 `--step`、`--say`、說明頁、連結，也沒有 `--check`）的題擋下，跟「要你做」開頭的一樣（#492：一題只寫要他改 7 個 Windows 設定，掛了兩小時）。
- `kit event`：CI、試跑、PR、上線的事件不是紅的、沒有行動在等、也找不到相關的卡時，只記在事件紀錄，不再貼到頻道、開一張「新的一句話」卡交給主管（開發部自己的 PR 綠了、合併了都會這樣開卡）；紅的照舊開卡交主管。
- 週額度用完（「resets Dec 16, 2pm」）時，辦公室停擺算到那天才結束；之前只讀時刻，當天就當成恢復，停擺中的卡被當成沒人動、一直催（#516）
- 卡上只剩一題在等站長答（例如 Natasha 的題開的卡），巡邏不再當成很久沒動靜（#527）
- 巡邏把卡交給主管後，同一件事一天內不再重交（之前每 35 分鐘重貼一次「請改派或決定」）（#492）

## 0.32.54（2026-12-15）

更新後要做：`kit self-update`。
- **對話壓縮失敗不再報成額度用完（#492）**：Claude 停在「Autocompact is thrashing: the context refilled to the limit」時，巡邏看到「limit」就掛「要你知道：Claude 用完額度停了」、附換帳號的步驟（12/15 home/t2），換帳號解決不了。現在要訊息裡也有「resets」（真的額度用完都會寫什麼時候恢復）才算。
- **卡做完了，掛給站長的題自動收掉（#492）**：12/15 有兩題前提早就不在還掛著（要停的程式已經沒了、被新版取代的 setup），掛題的是 root 的格、別格的話送不到它，沒人撤。巡邏現在看到題所屬的卡已做完，就收掉那題、在卡上說一聲；要簽章的題不動（由 root 收）。別台的格透過 hc exec 掛題也要寫 `--task <卡號>`（或 `--no-task "為什麼"`），以前只有本台的格要。
- **CI 從 home 叫別台的 kit sync 跑得完（#150）**：別台叫的 kit 只放行 sync 會跑的那幾步，少列了 claude-settings（寫 Claude 的設定）和 ver-record，CI 叫 Mac、svc-gpu、win-build 的 `kit self-update && kit sync` 每次結束碼 1。現在列進去了，單元測試核對清單跟 sync 實際跑的一樣。
- **格名已經帶機器名的服務讀得到別台的卡（#492）**：home 的 setup-approved 服務用 `HC_TERMINAL_ID=home/setup-approved`，轉到放卡那台時變成 `home/home/setup-approved` 被擋，12/14 起每 10 分鐘讀不到卡、沒替 home/t2 開「裝 setup NNN」。現在已經帶本機名的不再加一次。
- **從 home、home-ci 裡面連 8765 入口會被擋（#501）**：那裡只放 root 和 tailscaled 連，jay 連一次就是一次資安警報（12/15 兩格查模擬器入口各打了一次）。Claude 的指令裡有 `ssh home`／`ssh home-ci…`（或格就在 home 上）又用 curl、nc 這類連 8765，kit 會擋下，請改從 Mac 打，或請 root 的格打。
- **自動重開不會替人按提示（#492）**：送出 /exit 後要按 Enter 前再看一次畫面，停在權限、信任或問題提示上就不按，記成重開失敗、等人選。送出 /exit 之後的重開失敗（停在選單、找不到接回指令、接回沒起來），會用 `kit office say --tab <那格>` 開卡交給主管，不再只在 `kit status` 標紅。
- **答題答到一半停掉，題目不會不見（#492）**：寫進卡失敗就把題目放回；kit 答到一半死掉留下的 `.taking-<題名>`，巡邏過 10 分鐘放回去。
- **在別的頻道的卡上給自己接事會被提醒（#492）**：格子不在那張卡的頻道，卻給自己加行動，kit 提醒該由那個頻道的格做（行動照記）。主管、請人審的行動、卡上已經有別人派給它的事（有人請它來，infra、security 也是這樣進卡）不提醒；沒有按角色或頻道豁免的名單。
- **頻道標出已結束的成員（#492）**：`kit channel list`（和 `kit status --json` 的 `channels`）的成員裡，格已經不在 hc 跑著的（例如 12/15 被關掉的 home 審查格），文字版寫「（已結束）」，JSON 多 `ended`。巡邏照舊在格不在時告訴主管改派。
- **Agents 面板開的格也能自動重開、在同一格接回（#509）**：那種格分頁裡直接跑 `kit open`、沒有 shell，以前 kit 把自己換成 claude，送 /exit 就整格關掉、沒地方打接回指令（12/15 home 的下單線格就這樣沒接回）。現在 kit open 在這種格裡留著等 claude；巡邏重開時先留一個接回記號再送 /exit，claude 一關 kit 就用新版的 kit open 在同一格接回同一段對話。自己打 /exit 沒有記號，照舊整格關掉。這版以前開的面板格巡邏仍跳過（`kit status --json` 的 relaunch 寫原因），重開一次後就適用。分頁程式已結束的格，`kit tab resume` 改說要開新的一格接回、附上指令。
- **等別格回答等了 6 小時，巡邏叫醒那格一次（#492）**：行動寫 `--wait ask:<格>` 等某格回，過了 6 小時還沒回到，巡邏告訴那格一次，附上要打的那行（`kit task say N --kind reply --answers J "…"`）；只回進度、沒加 `--answers` 的不算回到。等站長答的題不在這裡（那些照題目的時間）。
- **格的資料夾被刪了，巡邏會建回（#492）**：kit 開的格還在跑、開格的資料夾卻不見了（12/15 home 一格的 `~/agents/…` 被刪），那格一重開就起不來。每台的巡邏（包括只管這台的 `kit office patrol --here`）看到會建回一個空資料夾（只有自己讀寫），並用 `kit office say --tab <那格>` 開卡交給主管；正在跑的那格的程式還掛在舊的（已刪的）資料夾，要重開那格才會在新資料夾裡起來。
- **`kit office patrol --here`（#492）**：只做這台自己的事（替留在舊規則、停下來的 Claude 格重開接回），不掃任務卡就結束。給卡片不放在這台的機器（home、win-build）用定時器跑，巡邏卡片照舊只在放卡那台跑一次。
- **不能重跑 main 的上線批次（#441）**：用 `gh run rerun`（含 `--job`）或 API 的 `…/rerun` 重跑時，kit 先問 GitHub 那一輪是不是 main（或 master）上 workflow_dispatch 開的上線批次；是就擋下，請你先修根因或等下一批。main 的重跑一天最多 1 次（目標），12/15 兩次重跑都被下一批蓋過、白跑。PR 的 CI 照常可以重跑；問不到 GitHub 就放行。
- **驗收通過時，等這題的收卡行動直接算做完（#507）**：卡上寫「accept-N 答了：通過就收卡；要改就派…」或「…掛驗收給站長」又在等這題的行動，以前驗收通過、卡收掉時會被搬到一張新的後續卡，還得再收一次空卡（12/15 #146、#416、#423）。現在答的是通過，「要改就…」那半句用不到，掛題的那項也已經做完，兩種都跟著原卡算做完；後面還寫了別的事（例如「過了再發版」）才照舊搬。
- **驗收題時間到照預設答，不會被兩格各答一次（#492）**：每一格的巡邏都會替時間到的題目照預設答；以前兩格同時答到同一題，卡上記兩個一樣的決定，卡上還沒做完的行動也被搬到兩張新卡（12/15 #295 搬出 #497、#498）。現在先搶到那題的才答，另一格不再答。另外「驗收題回了就收卡（預設通過，24 小時）」這種只在等驗收的行動，括號裡有逗號也算等驗收，卡收掉時直接算做完，不搬到新卡。
- **核准只認名單（#492）**：設了 `reviewer=` 的話，卡上「<sha> 給過／要改」只算 `reviewer=`、`reviewer.backup=` 和核准名單（`approvers=`）上列了這個頻道（檔案的 sha256 是 setup）的格。以前被派到「審…」行動的格也算，現在不算：角色和派工只用來送訊息，綁成 reviewer 也不帶核准權限。沒人在名單上的頻道（例如 #nook）要審查，把審查格加進名單。
- **卡上說話只送給還在做這張卡的格（#492）**：`kit task say` 沒有點名時，以前送給每一個曾經接過這張卡的格，做完離開的也一直收到；沒人接的卡還會轉給主管（三天 60 則）。現在只送第一個接的、還有沒做完行動的、一天內在卡上說過話的；已經結束的格不送（用 `--to` 點名的照送）；沒人接的卡只送開卡的格，開卡的格也不在了就只記在卡上、提醒你接卡或加 `--to`，不再轉主管。回覆也只回一天內說過話的人。
- **可以只收 CI 那台發的 CI 結果（#150）**：`kit event ci` 會叫醒在等這個 CI 結果的格，以前別台任何一格都叫得到，可以假造「CI 綠了」。放卡片那台的 `office.conf` 寫 `ci_from=home` 後，只有 home（跑 CI 的那台）自己叫的才做，其他台的格、經 home 轉送的別台叫會被擋下；沒寫照舊。寫了之後，home 的 CI 綠了也會照 commit 的 `Action:` 把那項標成做完（以前別台的 CI 叫來，這一步會被擋掉）；在等審查、等題目、等別的行動的不標（等到了也不標：那正是輪到要審的時候），標了會通知那項派給的格和寫的格。
- **規則、MCP 改了要重開的格，各台的巡邏自己重開（#492）**：以前只有 Mac 上 Herdr App 的 Kit 面板會幫忙重開，home、win-build 的格一直停在舊規則。現在每台的 `kit office patrol` 會重開自己這台、kit 開的 Claude 分頁：只在它停下來（idle、done）、輸入框空著時，送 `/exit`、確認它印的接回指令是同一個對話，再用 `kit tab resume` 接回。有背景 shell（run_in_background、Monitor）、停在權限或信任或問題的提示、輸入框有字、root 的格、底下在跑 `setup test`／`install-hold swap`／`ci-heavy` 的，一律不重開；同一格一小時最多一次，失敗了不再自己試。別台的格不碰。`kit status --json` 的 relaunch 那塊，巡邏管的格標 `"by": "patrol"`，附上舊了多久（`since`）、為什麼還在等（`why`）、上次試的結果（`last`），Kit 面板不會再去重開這些格。Mac 預設不開（Kit 面板照舊做），`office.conf` 寫 `relaunch.patrol=on` 或 `off` 可以改。
- **標做完時，證據裡提到別台的檔不再整筆擋下（#79）**：`--proof` 已經有 commit、#號碼或 `機器:/路徑`，句中順口提到一個別台的路徑（沒寫機器名）在這台找不到，以前整筆擋下（12/14 一天 45 筆「檔案找不到」有 43 筆是這種）。現在有其他證據就不擋；只靠一個路徑當證據的，路徑還是要真的在。
- **別台叫的 `kit sync` 不再被自己擋下（#150）**：home 的 CI 用 `hc exec` 叫別台 `kit sync` 時，kit 自己接著跑的 `kit sync-fetch` （還有 `sync-skills` 等其他步驟）也被當成別台叫的再檢查一次，被擋掉，各台換版後同步失敗。現在通過檢查的 `kit sync` 自己接著跑的這些步驟不再重複檢查，它叫的其他 kit 指令照樣檢查（別台送不進這個標記：core 會丟掉別台送來的 `HC_` 開頭變數）。
- **卡上說話不再送給早就回過的人（#150）**：`kit task say --kind reply` 會順便送給卡上最後一個說話的人；以前就算你早就回過他、後來是在講別的事，他還是會收到（12/14 一張 qt-app 卡上的說明頁，送到了幾小時前在那張卡審過 setup 的審查格）。現在你在他之後已經說過話，就不再送給他。
- **結束的格不再害主管一直收轉寄（#150）**：卡上派給一格的行動，那格結束了又沒有同一個角色的新格接手時，以前每一次叫醒都另外轉一則給主管；一格掛在很多張卡上，主管就一直收到。現在巡邏報過那格、或這張卡已經記過一次，就不再轉。角色改名（`kit agent … rename`）時，已經結束、記在舊名下的格也跟著改到新名，它剩下的行動會交給新名現在的格。目標（`goal.<key>=`）的負責格不在了，巡邏會在結果裡點名，並一天提醒主管一次去改 office.conf。
- **目標卡被重新打開後還會自己收卡（#150）**：kit 自動收掉目標卡後，有人在那張卡加行動，卡就被改回「進行中」，但 kit 不再認它是目標卡：數字早就達標也不收，巡邏一直報「目標卡過了期限」（12/14 #347 掛了 13 小時），數字再超標時還會多開一張。現在 kit 用卡名和卡上的目標找回同一張卡（手開的同名卡不算），數字在上限內滿 2 小時就收卡，不會多開；卡上還有別人加的行動沒做完時先不收，在卡上說一聲等哪幾項，做完再收。
- **綁了角色的格會拿到那個角色的規則（#485）**：以前只有 `kit open --agent` 新開格的那一刻，才會把角色的規則、技能、MCP、外掛放進格裡；之後才綁角色（`kit tab bind`），或角色檔後來加了規則，開著的格都拿不到。現在 `kit sync` 和 `kit tab bind` 會讓每個綁了角色的格跟角色檔一致（缺的補上、角色不再列的拿掉，`kit add --tab` 自己加的不動）；那格的程式還在跑、又是要重開才讀得到的（角色檔、規則、MCP、外掛），排進重開清單，Kit 面板等它停下來就重開接回。
- **角色可以改名（#476）**：`kit agent <舊名> rename <新名>` 在來源裡改檔名（git 有的用 git mv）、`name:` 改成新名、`was:` 記下舊名，這台綁舊名的格和 `memory/<舊名>` 馬上跟著改；別台 `kit sync` 時照 `was:` 跟著改（新的記憶資料夾已經有，就把舊的補進去，同名的留新的）。核准清單認的角色名（`/etc/qt-roles`，還有每台都算的 server-root、reviewer、security）不能改名，也不能改成它們。再用 `kit push` 送出。kit api 1.70。
- **要你簽章的題不會被偷換成不用簽的（#297）**：以前任何格掛新題時寫「取代「X」」、`--replaces X`，或用同一個名字重掛，就能把要你按指紋的題換成一般題。現在換掉要簽章的題，新題也要 `--sign`；別台轉來的題（例如 win-build）不能蓋掉別格掛的題，文字裡的「取代」也不算數，要換只能 `--replaces` 自己的題。

- **改了角色（agent 檔），每一格重開時都拿到（#385）**：以前 `kit open --agent` 只在分頁第一次開時抄一份 agent 檔和它的規則、技能、MCP、外掛，之後改了角色，已經開過的格永遠是舊的（同一個角色兩格各拿到不同版）。現在每次開（重開）都照 agent 現在的樣子再抄一次，agent 拿掉的從分頁拿掉；`kit add --tab` 加的留著。開著的格要重開才換。
- **核准名單上的審查格不用另外派「審…」也算（#385）**：以前只有 office.conf 的 `reviewer=` 那一格，或卡上有一項「審…」派給它的格，說「<sha> 給過」才記成審查；核准名單（`approvers=`）上管 qt-app 的 home/t1y 審完 qt-app 的卡會被擋成「不是審查的格」。現在名單上這張卡頻道的 reviewer 也算（同角色互審、不在名單的照舊擋）。
- 卡上巡邏寫的話顯示成「kit：巡邏：…」，不再顯示成「你：巡邏：…」（每個人看都以為是自己寫的，#385）。
- **背景開的格會出現在左欄（#385）**：`hc run --bg` 裡跑 `kit open … --tab <名字>` 開的格以前沒有分頁，站長在 Herdr 左欄看不到（home/t1y）。現在 kit 開格時看到這一格沒有分頁、也不是子 agent，就放進這台 agent 最多的那個工作區（Herdr 自己收進去）；這台一格都沒放進工作區時，印一行說怎麼放。
- **用名字開的格，卡上認得出它（#385）**：`kit open --tab reviewer-qt-app` 這種用名字開的格，在別台動卡時以前被記成 `home/reviewer-qt-app`，標不掉派給 `home/t1y` 的行動、也叫不醒；現在照它在 hc 的格子編號記（`home/t1y`）。用 root 跑的格（`/root/agents/<頻道>`，開在 root 自己的 core）不照格子編號：那邊的編號跟 jay 的不是同一套，照舊用它的名字（`home/root-qt-app`）。

- **不再出現「去某一格打字」的題（#385）**：題目叫你到哪一格、哪個終端機打字的（例如「同意就在 t2 那格打…」），kit 擋下、要掛題的格改成給按鈕讓你在 App 按；真的只能你親手做的才例外。

- **要你簽章的題，`kit pending recheck` 也會查進度（#433）**：以前碰到 key-／secret- 這類題直接回 1、不更新進度；現在照樣跑 `--check`、App 看得到「2/3 已到」，查過了也不替你答，還是要你自己按指紋。

- **卡放在別台的格，也看得到「先做（等的到了）」那幾項（#453）**：以前 home 這類格（卡在 Mac 上）停下來檢查時，等的事到了的行動整行被漏掉，那格不知道輪到它（#385 行動 58 等了 6 小時）。現在照樣列出、排在最前面。
- **一輪做很久的格（含 root），中途也看得到新輪到它的事（#454）**：Claude 多一個 PostToolUse 鉤子 `kit task stopcheck --mid`：最多每 5 分鐘查一次，有新輪到這格的行動才插一句「新輪到你的事」。以前 root 格收不到訊息，要等整輪做完才看得到。
- **root 照頻道分格（#385）**：核准名單上 `server-root` 那一行的第三欄改成「接哪些頻道的安裝」，`--agent server-root` 照卡的頻道送到那一格；root 格說「給過」一律不算審查。派給 root 格的行動，文字要是裝 setup、放 `ok/`、`approved/` 的放行檔，或寫「要 root：為什麼」，不然 kit 擋下、叫你給頻道裡管它的格。
- **agent 換格，卡上的事自己跟過去（#437）**：同一個 agent 開到新格（舊格關了），巡邏把舊格名下沒做完的行動改派給新格（新格會收到）、在卡上記一句、頻道成員換成新格，會議裡新格回的也算；找不到新格就馬上告訴主管。`kit open --agent <名字>` 在 Herdr 格子裡沒帶 `--tab` 也會記這一格是那個 agent 的，不用記得加 `--tab-env HC_TERMINAL_ID`。
- **等的事到了、那格卻沒動，也算派了還沒動（#452）**：行動用 `--wait` 等別的事，等到之後接的格在卡上一句都沒說，狀態算「還沒動」、從等到的時間起算；巡邏過了 `TASK_ACTIDLE`（30 分）就叫醒它，叫兩次還沒動就告訴主管。以前等到就算「在做」，那格沒碰過也沒人追（#385 行動 58 等了 5 小時沒人發現）。
- **行動都做完、卡沒自動收的，巡邏叫接卡的格收卡（#150）**：卡上行動全部做完超過 2 小時、卡還在做，但因為有寫怎麼驗證或是站長開的，不會自動收，巡邏就叫接卡的格（沒人接就叫主管）收卡，或在卡上說還差什麼；同一批只叫一次，不用等到「很久沒有動靜」才報。
- **重開格子不會停在「這段對話是別的帳號的」（#436）**：`kit open claude -- --continue`（或 `--resume <id>`）要接回的對話是換登入之前另一個帳號的，kit 改開新對話，不再停在只有站長能按的提示。
- **巡邏會自己催卡住的卡（#150）**：放卡片那台的 `office.conf` 寫 `patrol_nudge=35`，Kit 面板定時跑的巡邏每 35 分鐘就催一次卡住的卡和沒人回的頻道問題（跟 `kit office patrol --nudge` 一樣），不用再有人手動巡。
- **按好幾次「做好了」不會開好幾支重查（#433）**：同一題只有一支在背景重查；題目在別的地方答掉了，重查就停，不會一直跑到 10 分鐘。
- **`kit open --tab <名字>` 開的格，說明頁的進度看得到了（#385）**：`kit note --page` 寫的 status.json 改放在 Herdr 格子編號的資料夾（跟說明頁、回覆 hook 找的一樣），不再放在分頁名字的資料夾，站長在旁邊看得到、hook 也不會一直說沒進度。
- **測試叫不到真的 kit（#150）**：環境變數 `KIT_OFF=1` 時 kit 什麼都不做、結束碼 1：測試裡就算 PATH 被改過，也叫不到真的 kit、不會動到真的任務卡；kit 以 hook 身分跑（`--hook`、`*-hook`、Codex 的 `codex-guard`）時不認它，守門不會因為環境裡有它就放行。
- **Windows 的 kit 測試不再看到測試外面的 agent（#431）**：kit-rs 往上找自己在哪個 agent 底下（`kit pending add`、`kit note`、`kit agents`、hook 找 Claude）時，`KIT_PROC_TOP` 指的就是 kit 自己算的那一層（Windows 上是啟動 kit-rs.exe 的程序）也會停，不再往上找；之前在 agent 格裡手動跑測試，會找到外面真的 `claude.exe`（`win-same-c` 的「pending add, no agent above」因此紅）。
- **kit 自己建的 `~/agents/<分頁>`，Claude 直接信任（#425）**：`kit open claude --tab <分頁>` 從家目錄開、kit 改在 `~/agents/<分頁>` 開時，kit 在 `~/.claude.json` 把這個資料夾設成信任，背景開的格不會再停在「要不要信任這個資料夾」。只信任 kit 自己建的（這次建的，或之前建時有記下來的）、權限 0700、是你的、不是捷徑的資料夾；家目錄、你自己建的或挑的資料夾一律不碰。原本那一格的設定（之前有沒有信任）kit 有記下來，跟 `kit add --dir` 放 MCP 時一樣。
- 新：`--check` 的命令結束碼 10 表示「做了一部分」（例如三台要各按一次）：最後一行當進度，記成 `check_result.state` = `partial`，Kit 面板用灰字顯示進度、不顯示成錯誤；題目留著（#433）。
- 改：站長親手做的題，一步寫「按三次」「按 3 次」算 3 步，超過 2 步一樣擋下（#433）。
- 新：`kit pending recheck <題名> [--for 秒]`：馬上跑那題的 `--check`，不用等下一次巡邏（5 分鐘）；過了就當站長答「做好了」。給剛做完自己那一步的程式（例如送好金鑰的服務）叫；`--for 600` 每 5 秒再查一次、查到過或時間到為止，Kit 面板在站長按「打開」之後用它（#433）。
- 改：站長按「做好了」但檢查還沒過（例如三把只到兩把）時，kit 自己在背景每 5 秒再查，最多 10 分鐘，過了題目馬上收掉，不用等巡邏、不用出題的格另外寫（#433）。
- **commit 前擋到 Windows 會壞的寫法（#431）**：kit 的 commit-msg 鉤子只看這次新增的行，擋下 `.ps1` 有中文卻沒 UTF-8 BOM、PowerShell 7 才有的寫法（`&&`、`||`、`??`、`?.`、`a ? b : c`、`ConvertFrom-Json -AsHashtable`、`ForEach-Object -Parallel`）、`Set-Content`／`Add-Content`／`Out-File` 沒寫 `-Encoding`、`.cmd`／`.bat` 的行不是 CRLF、`tests/gold` 裡有這台的路徑（`/home/<人>`、`/Users/<人>`、`C:\Users\<人>`）或不該公開的字（主機名、帳號名只提醒：主機叫 home 時每條路徑都有這個字）；`rs/` 裡只切 `\n`、沒去 BOM、只有 `cfg(unix)`、用 `/` 拼路徑、git 沒加 `core.autocrlf=false`、測試用 sleep／現在時間／pid、stdout 和 stderr 合起來比，只提醒不擋。推之前也可以自己跑 `kit check --diff [<base>]`（預設比上游分支；`--cached` 看要 commit 的）。
- **`kit run`、`kit open claude --agent`（沒有 `--tab`）不再問「要不要加這個資料夾」（#432）**：agent 的 skill 改放在開 Claude 的資料夾裡（`.kit-run.XXXXXX`，權限 0700，裡面的 `.gitignore` 讓 git 看不到它），Claude 已經信任那個資料夾，不會再跳「Adding a new directory」；Claude 結束就刪掉。提示和 MCP 設定（可能有 token）照舊放在 `$TMPDIR`，不會進專案資料夾（專案在雲端同步的資料夾裡也不會被傳上去）。在家目錄開、或那個資料夾寫不進去時，照舊放在 `$TMPDIR`。Codex、omp 照舊。
- **`kit tab rm` 把 kit 給 `~/agents/<分頁>` 的信任收回（#425）**：分頁清掉時（`kit tab rm`、`kit tab keep`），`~/.claude.json` 裡 kit 替這個資料夾加的信任改回原來的樣子（原本沒有就拿掉）；資料夾還在時 kit 記的「這是 kit 建的」留著，同名再開會再給信任，資料夾不在了才清掉；你自己設的別的資料夾不動。Windows 沒有權限和擁有者可以比，只看是不是 kit 建的、不是捷徑。
- **`--proof` 證據不夠，改成擋下（#79）**：`kit task act N K done`、`kit task done N` 的 `--proof` 只寫一句話、寫到的檔案找不到、寫到的 commit CI 是紅的或還在跑，原本只印「提醒（之後會擋下）」還是記成做完；現在直接擋下（`usage`，結束碼 1），沒記成做完，照它說的補上證據再標。被擋的照樣記一行到 `notes/tasks/proof-warn.tsv`。kit 自己標的做完（巡邏自動收卡、目標數字回到上限內自動結卡、站長驗收通過、CI 全綠標掉行動）不擋。別台的檔寫在機器名字後面就好（`home ~/x`、`home 的 ~/x`、`home /x`、`home:~/x`，機器是 kit 認得的：`hc machine ls`、別台的格），這台不再去找它。
- **kit 自己標做完時證據不夠也記一筆（#79）**：`KIT_AUTODONE=1`（巡邏、站長驗收、CI 綠的自動標記）照舊不擋，但在 `notes/tasks/proof-warn.tsv` 記一行，原因前面寫 `autodone：`，有人拿這個環境變數繞過證據檢查看得到。

## 0.32.53（2026-12-14）

更新後要做：`kit self-update`、`kit sync`（Mac、Linux、Windows）。Windows 上開著的 Codex、omp 要關掉重開（它們的 hook 還叫舊的 `lib\kit.ps1`，`kit sync` 改寫後才叫 `kit.cmd`），Codex 會再問一次要不要信任 kit 的 hook（在 Codex 裡 `/hooks` 按信任）。

- **要站長簽章的題由 root 清單決定（#297）**：除了原本的 `real-`、`key-`、`secret-`、`dbw-`、`del-`、`money-`、`sec-`，root 可以在 `/etc/herdr/sign-prefixes` 一行寫一個前綴（例如 `prod-`）再加；檔和資料夾都要是 root 的、別人寫不了，kit 才讀。名字是這些前綴的題，就算題目檔裡沒寫要簽（例如有人直接寫進 pending 資料夾），`kit status --json` 也顯示 `sign: true`，沒簽的回答一律不收。
- **派工時說對方手上多少件（#300）**：`kit task act N "…" --agent <格>`（新行動或 `act N K --agent` 改派）時，那一格在所有沒做完的卡上還沒做完的行動超過 20 件，印一行「提醒：<格> 手上還有 N 件沒做完的行動；急的先 kit task set N level 優先，或改派給別格」。照樣記下、照樣送；派給自己不提醒。
- **巡邏列出放了 3 天沒動的行動（#300）**：`kit office patrol` 把超過 3 天沒動（沒有新訊息、沒改等待、沒改文字）又還沒做完的行動，照負責的格合成一則送去：「這幾件超過 3 天沒動：#卡 行動 K …」，還要做就照常做或改等別的，不做了就 `kit task act N K drop --why …`。同一格一天只送一次；在等的東西還沒到的（例如 `--wait ask:…` 站長還沒答）不算沒動。
- **「已有 N 個沒做完的行動」少跳（#377）**：長卡做完一項又加一項、在門檻上下來回時，同一張卡一天只提醒一次（記在任務資料夾的 `<N>.many`）。
- **kit 開的格不再開在家目錄（#296）**：`kit open claude|codex|omp --tab <分頁>` 在家目錄（`/Users/<你>`、`/home/<你>`、`%USERPROFILE%`）開時，改在 `~/agents/<分頁>` 開（沒有就建，權限 0700），並說一聲。在家目錄 Claude 開起來會掃整個家目錄（Mac 一直跳「想要取用其他 App 的資料」），也不記信任、每次重開都問。接回舊對話（`--resume`、`--continue`、Codex 的 `resume`）照舊在原本的資料夾，對話不會斷；之前開在家目錄的格，下次全新開時才換過去。`~/agents` 或 `~/agents/<分頁>` 是捷徑（連結）時不開、說為什麼。新資料夾第一次開，Claude 會問一次要不要信任。
- **審查格卡住改派備援，回來後改回去（#275）**：審查格停在提示（權限、信任、選項這類等人按的畫面，hc 顯示 blocked）或沒在跑超過 `KIT_REVIEW_STUCK` 分鐘（也可以寫在 `office.conf` 的 `reviewer.stuck=`，預設 10），`kit office patrol` 把派給它、還沒做完的行動改派給備援，在卡上寫一句（寫原本給誰），被改派的格照常被叫醒。審查格回來（不再停在提示）後，**還沒做完、而且還在備援手上的**改回給審查格，卡上寫一句、兩格都告訴；已經做完、或之後有人手動改給別格的，不動。審查格和備援照 `office.conf` 的 `reviewer=`、`reviewer.backup=`；沒設就照核准名單（`approvers=`）上角色 reviewer 和 security 的那一格（不照格自己綁的名字）；找不到就不做。審查格在別台的，這台的巡邏看不到它的畫面，不動。
- **送審的檔給過前對 sha（#275）**：`kit task act N K --wait review:<檔>` 記下檔案的整串 sha256（和檔案在哪台、哪個路徑）。審查格回「<sha> 給過」（`kit task say`，或 `kit task act N K done --proof "<sha> 給過"`；done 的 --proof 現在也會記成審查、叫醒在等的格）時：前 16 碼以上或整串 64 碼才算（8 碼太短，送審的格可以磨出前 8 碼一樣的新檔；commit sha 照舊 7 碼以上）；給過的 sha 卡上沒有行動在等，不記成審查，說給過的是哪個、在等的是哪個；給過的是之前送審的舊版、或檔案在送審那台而送審後又改了，擋下，說是哪版、現在是哪個 sha，提示重送 `--wait review:<檔>`，done 不會標成做完。審查格標自己的「審 <sha>」行動 done --proof "<sha> 給過"，而卡上別的行動在等別的檔：照常標做完，只多一行說沒記成審查。檔案在別台或已經不在了，照送審時的 sha 算。
- **卡頂列出定了的事和進度（#300）**：`kit task say N --decision "選 a：…，因為…"` 把這一句標成決定，`kit task show N` 開頭的「定了的事」列出來（決定 #1、#2…）；改主意用 `--decision --replaces K`，舊的不再列（`--all` 看得到，標「已被 #K 取代」）；站長定的（他答的題、時間到照預設的、他在自己終端機說的）只有站長能取代，格來取代會被擋下，要改就掛題問他。站長答了卡上的題，那個回答自動算一則決定（時間到照預設的也算，標出來；收回就不算）。`kit task say N --update --health on-track|at-risk|off-track "…"`（也可寫 正常、有風險、偏離）是進度更新，卡頂顯示最新一則：「進度：有風險（t3，2 小時前）：…」。`kit task show N --json` 最後多了 `decisions`（每則的 `k`、`text`、`at`、`question`、`replaces`、`replaced_by`、`withdrawn`、`live`）和 `health`（`state`、`color` green／yellow／red、`label`、`text`、`at`，沒有是 `null`）；`thread` 裡標過的那則多了 `decision` 或 `health`。
- **Windows 的 `kit list --json` 跟 Mac、Linux 同一份程式（#371）**：之前 Windows 用另一份照舊 kit.ps1 寫的程式，現在三個平台算法一樣，只有路徑（`\`、大小寫不分、`C:\` 是最上層）和查程式的方式不同。Kit 面板在 Windows 上看到的會跟 Mac 一致：`--pid` 會真的讀對話紀錄判斷 skill 載入的是不是新版（之前改過就一律 `unknown`）；`claude_mcp` 照這台的設定（之前一律 `config`）；參數打錯的訊息跟其他平台一樣。
- **核准紀錄過時會說（#370）**：只核 kit 本身簽章的台（`self_update_approvals`），origin 已經有核准紀錄沒有的新 commit、而且這台拿到超過 1 小時（看 clone 裡 origin 分支的 reflog），`kit self-update` 說「核准紀錄過時」、寫出卡在哪個 commit 和怎麼更新、結束碼 1、kit 不動，不再說「已經是最新」。剛拿到不到 1 小時的（多半是還沒簽）照舊不裝、不多說。
- **核准紀錄過時會說（#370）**：只核 kit 本身簽章的台（`self_update_approvals`），已經裝著核准的那版、origin 卻有核准紀錄沒有的新 commit、而且這台第一次拿到這種 commit 超過 1 小時（看 clone 裡 origin 分支的 reflog，之後一直有新推也照第一次算），`kit self-update` 說「核准紀錄過時」、寫出卡在哪個 commit 和怎麼更新、結束碼 1、kit 不動，不再說「已經是最新」。剛拿到不到 1 小時的（多半是還沒簽）照舊不裝、不多說；裝著的比核准的舊，照常換到核准的那版。
- **kit 換上失敗有人知道、不會換到一半（#422）**：`kit self-update` 每次結束都寫 `~/.config/agentkit/state/self-update.json`（`result` 是 ok、skipped 或 failed，`why` 原因，`want` 要的 commit，`have` 裝著的，`kit_rs` kit-rs 自己說的 commit，`version`、`before`、`at`），CI 的 kit-versions 讀它把原因寫出來。換之前把 kit 的檔留在程式資料夾的 `.prev`、kit-rs 留成 `kit-rs.prev`（Windows `kit-rs.prev.exe`）；裝到一半失敗、kit-rs 沒換成、或新的 kit-rs 放上去後 `--version` 跑不起來、說的不是這一版，就整個換回原本那一版，結束碼 1、說原因（以前 kit-rs 沒換成也是 0；Windows 會留下新的 `.rev` 配舊的 kit-rs.exe，kit.cmd 整個不能用）。新的 kit-rs 放上去之前也先跑一次 `--version`。換之前就沒有能跑的 kit-rs 的，照舊往新版走。`kit --version` 後面多印正在跑的 kit-rs 自己的 commit（`kit 0.32.53 (abc1234) kit-rs abc1234`），跟裝的不是同一版時說一聲。
- **等 GitHub PR 的 CI 全綠（#274）**：`kit task act N K --wait ci:pr/<號碼>@<sha>`（或 `ci:pr/<owner>/<repo>/<號碼>@<sha>`；短的在那一格的資料夾用 `gh` 解出 repo 存起來）。巡邏每輪用 `gh pr view` 查一次：已回報的 checks 全綠（SUCCESS、NEUTRAL、SKIPPED）、head 還是那個 sha 才算到（還沒登記的 check，例如 workflow_run 觸發的，看不到，可能提早算綠）；有紅的記紅、說哪個 check；head 換了叫醒你一次、繼續等。gh 查不到這輪略過。紅了之後在 GitHub 重跑同一個 sha，照樣 `--wait` 同一個鍵：不看之前記的紅，巡邏一輪內照 GitHub 現況判。不用再自己寫背景迴圈等 PR。
- **設計稿釘在卡最上面，別台的格也拿得到（#371）**：`kit task say N … --page <檔>` 附的檔（2 MB 以內），在放卡那台存一份到任務資料夾的 `<N>.pages/<檔名>`；卡在別台時檔案跟著指令一起送過去。同名再附一次就是新版。超過 2 MB 照舊只記路徑，並說一聲；只存 html、htm、md、txt、pdf、svg 和圖（png、jpg、gif、webp），其他的（例如附錯的 `.env`）只記路徑、說一聲。從別台送來的只存跟著指令送來的內容，不讀放卡那台同名路徑的檔。`kit task design N` 印最新那份的標題（html 的 `<title>`，沒有就是檔名）和路徑，`--path` 只印路徑，`--cat` 印內容；卡在別台時一樣能用。`kit task show N --json` 和 `kit status --json` 的每張卡多了 `design`（`title`、`path`、`url`、`machine`、`at`，沒附過頁是 `null`），電腦版和手機可以在卡最上面畫「設計稿：<標題> ›」。很多格在做（4 格以上，或 8 項以上行動）、還沒做完卻沒附任何頁的卡，`kit office patrol` 一天提醒接卡的格一次去附。
- **`--proof` 少誤判（#79）**：CI 只查證據裡說「綠、全過、都過、green、pass」的那個 commit（同一句裡的；審過、讀過的 sha 不查），看它現在的狀態（紅了又重跑算還在跑；試跑 scratch 綠也算綠）。`home：/路徑`（全形冒號）當成別台的檔，不在這台找。7 碼以上的十六進位都算證據（sha256 的 64 碼、全是數字的 sha 也算）。卡上附過的檔（`--page`、`--shot`）寫到檔名（有沒有副檔名都行）也算；卡在別台時由放卡那台看。還是只提醒、不擋。
- **等站長卻沒掛題的行動，巡邏提醒去掛題（#365）**：行動等 `on:jay-…`、或寫著「等站長」卻不是等一個題，站長的清單上看不到。`kit office patrol` 告訴那一格一次：`kit pending add "要你同意：…" --task <卡>`，行動改 `--wait ask:<題>`。
- **行動做完了、它等的題還掛著，巡邏提醒一次（#365）**：卡上的行動做完了，它 `--wait ask:<題>` 等的題還在站長的清單上、也沒有別的行動在等，`kit office patrol` 告訴那一格一次（同一格的合成一則）：不用答了就 `kit pending done <題>`。
- **沒設核准名單時，審查、資安、root 也不照格自己綁的角色派（#385）**：`office.conf` 沒有 `approvers=` 時，`--agent reviewer|security|server-root` 一樣不送給自己綁了這個名字的格，說「沒設核准名單」，要給就寫那格的位址。
- **`kit add`、`kit rm` 不再弄丟 `self_update_approvals`、`self_update_signers`（#370）**：`kit add`、`kit rm`、`kit init`、`kit sync` 自動加 include 的來源時會重寫 `machine.yaml`，之前只寫回 `approvals`、`signers`，這兩行悄悄不見，`kit self-update` 變回不核簽章（核准模式先前把 kit 的 clone 切到 detached HEAD，之後也不會再往前）。現在照原值寫回；這兩行有寫、kit 卻讀不出值（縮排、加引號）就不改 `machine.yaml`、結束碼 1，修好再試。`kit status --json` 在 `approvals` 後面多 `self_update_approvals`、`self_update_signers`（`machine.yaml` 有這兩行才有；讀不出值是 `null`）。退版要兩步，見 README「只更新 kit 本身時核簽章」。
- **kit 本身只換到簽過的版本，規則和技能照常同步（#370）**：`machine.yaml` 寫 `self_update_approvals: <核准紀錄>` 和 `self_update_signers: <allowed_signers 檔>`，`kit self-update`、`install.sh`、`install.ps1` 只裝核准紀錄裡、簽章對、序號沒變舊的那一版，kit-rs 的 sha256 也照紀錄核；抓不到紀錄就維持原版、結束碼 1。跟 `approvals:` 不同，規則、技能的來源照舊跟 git 走，各格 `kit push` 的規則不用簽也同步得到。用另一個名字，舊版 kit 讀到不會當成整套核准；也因此換上這一版之前，舊版 kit 照舊不核。這兩行有寫、kit 卻讀不出值（縮排、加引號）就停下來不更新，不當成沒設。
- **機器人開的 PR 紅了、沒人在等，交給那個頻道的管線格（#365）**：`kit event … fail --by <開 PR 的帳號>`，帳號結尾是 `[bot]`、`office.conf` 有 `channel.<頻道>.pipeline=<格>` 時，開的卡交給那一格，不給主管；沒寫或是人開的照舊給主管。
- **上線或合併了，提醒推的那格標掉卡上的行動（#308）**：`kit event ci <sha> ok`（不是 `ci:pr/…` 的 PR 檢查）、`kit event pr <號碼> merged|deployed`、`kit event deploy <號碼> deployed` 時，照 commit 的 `Task: N`（或 `--task`、說明裡的 `Task: N`）找到卡，推的那格（commit 的 `Herdr:` 行、CI git 的 `refs/by`、`refs/by-h`；PR 的看說明寫到的格）在那張卡上還沒標、也沒在等別的事的行動，送一則提示：「#N 已上線（<sha>），你的行動還沒標：…。做完就 kit task act N K done --proof '…'」。只提示，不幫你標；這次事件已經叫醒的不重複提示；同一格同一個行動一天只提示一次（卡上記一則「提示 <格> 標行動：…」）。卡在別台時，這台讀到的格跟著事件送過去。
- **事件沒人等時，名字很像的只列 3 個（#377）**：`kit event on <名字>` 沒有行動在等時，列出名字很像、正在等的最多 3 個，再寫共幾個，不再一長串。
- **Mac 上擋編譯和長測試時，說小測試也要包（#377）**：hook 看不出一個測試跑多久，幾秒的也要包 `lockf … taskpolicy -b`；說明裡補一句，鎖被占著就加 `-t 60`。
- **「審 A..B」算審 B（#377）**：派審查時寫範圍，kit 看範圍尾端的 sha 判斷是不是已經審過、已經派過，不再拿開頭那個舊的擋下。
- **一格停在 Claude 登入畫面，巡邏掛題請你登入（#150）**：換帳號後，做到一半的格會停在「Paste code here」登入畫面一直不動。巡邏看到就掛一題「要你登入：<機器/格> …」，附 `hc attach <格>` 的步驟；登入好、畫面不見了，題自己收掉。
- **收卡不再收掉別張卡在等的題（#377）**：`kit task done` 收卡時，卡上沒回的題如果還有別張開著的卡有行動在等（`--wait ask:<題>`），那題留著，並說是哪張卡在等；其他沒回的題照舊跟著收。
- **kit 和 Kit 面板分開測（#422）**：home 的 CI 一輪只測 agentkit 或 herdr-jay 其中一個，另一個用已出版的版本。兩邊要一起改才會過的，先推 agentkit、等它出版，再推 herdr-jay；一起推的話，herdr-jay 那輪會一直紅到 agentkit 出版。
- **每個頻道一個審查格（#385）**：核准名單上同一個角色有兩格以上時（例如 `home/t1h reviewer setup,herdr,security`、`home/<另一格> reviewer qt-app`），卡上派給 `--agent reviewer` 的行動、叫醒、回覆，送到第三欄寫了那張卡頻道的那一格（名單寫舊頻道名，例如 orderline，也算成併進去的 qt-app）。兩格都能審、沒有一格能審、或不是在卡上派（沒有頻道），照舊不送，說是哪幾格、什麼頻道，要給就寫那格的位址。名單上只有一格時跟以前一樣。巡邏把卡住的審查還給審查格時不看頻道，同一個角色有兩格就不知道給誰：這時在 `office.conf` 寫 `reviewer=<那一格>`。誰能說「給過」照舊看說話那一格在名單上能核准什麼，沒有放寬。
- **審查、資安、root 的角色只照核准名單派（#385）**：`--agent reviewer|security|server-root` 只送到 home 上 root 管的核准名單寫的那一格；名單上沒有、讀不到名單，不改送給自己綁了這個角色的格；名單上同一個角色有兩格也不送。三種都會說為什麼，要給就寫那格的位址。
- **照角色找得到別台的格（#385）**：`kit office patrol` 每 10 分鐘記下別台每一格是哪個 agent（`tabs/.far`）。之後 `--agent reviewer`、`--to home/reviewer` 這種寫角色名字的，會送到它現在那格；別台的格關掉、同一個 agent 開在新的一格時，寫著舊位址的行動和訊息也送到新的。要先在那一格跑過 `kit tab bind <agent>`（`kit open --agent` 開的本來就有）。核准名單（`approvers=`）上有的角色例外：只送到名單寫的那一格，別格自稱也不算。
- **同一格不再有兩個位址（#385）**：`<主機名>/<格>` 和 `office.conf` 的 `<machine=>/<格>` 都算這台的那一格。
- **同一份不會叫人審兩次（#385）**：`kit task act N "審 <sha>…" --agent <格>` 時，那格已經給過這個 sha、或卡上還有一項沒做完的同一份審查，就不再開，並說在哪一項。換別格審、換了 sha 照開。請人審的那項寫了 `--wait review:` 時不記等待（那是它自己要給的結果；以前會讓審的格看不到輪到它）。
- **等不到的事件會提醒（#365）**：行動等 `on:<名字>` 超過一天、卡上又沒有哪一項寫著會發它，`kit office patrol` 告訴等的那格一次（同一格的合成一則）。
- **緊急任務開著時，其他任務讓路（#365）**：有一張「緊急」任務正在做時，其他只是很久沒有動靜的任務不算卡住、不催、不開根因卡，`kit office patrol` 寫一行「讓路給緊急的 #N：…」。那張緊急的自己也很久沒動靜就照舊催。
- **驗收題還沒答，不能先收卡（#365）**：`kit task done` 時站長的驗收題還掛著就擋下、說是哪一題；他答「通過」或到期照預設通過時照舊自動收卡。不用他驗了，先 `kit pending done <題>` 收回；收了卡還要留著那題（之後再驗），加 `--keep-ask`。
- **頻道裡的告知不算沒人回（#365）**：agent 在頻道說的話沒有在問人（沒有問號、請、誰、嗎…），或開頭是「（通知」，巡邏不再列成卡住；站長說的照舊。
- **PR、CI 的事件記到提到它的任務（#365）**：沒有行動在等時，先找還沒做完的行動裡寫了那個 PR 號（`#5821`）或 commit 的任務，記在那張；以前會另開一張給主管。
- **提醒少一點（#377）**：`kit event on <名字>` 沒有行動在等時，只列名字很像的（可能拼錯），不再列出所有在等的。一張任務沒做完的行動太多時，只在剛超過的那次提醒，之後每加一項不再說。`kit task act <任務> <行動> drop --why` 超過 300 bytes 時照收，卡上記前面一段、全文另存（跟 `--proof` 一樣），不再退回。`kit task say --to <格> --kind notice` 會說只記在卡上、沒有送（行為不變）；`--kind fyi` 送不到時不再替對方開行動。
- **叫醒的訊息改短（#377）**：「等的事到了」「等的時間到了」裡的行動文字超過 40 個字時，只寫前 20 個字，後面附 `kit task show <任務> --act <行動>` 看全文；40 個字以內照舊。
- **行動可以改文字（#377）**：`kit task act <任務> <行動> --text "新的文字"`。不是自己的那項會告訴負責的格；原本的文字記在卡上。做完的不能改。
- **第二版送審，審查跟著換（#377）**：同一個行動從 `--wait review:<舊 sha>` 改等 `review:<新 sha>` 時，派給別格、寫著舊 sha 的那項審查會換成新 sha；已經收掉的就照樣再派一項給同一格。已經有寫新 sha 的就不動。
- **派事當場通知（#363）**：`kit task act <任務> "…" --agent <別格>` 馬上告訴那一格，並印「（送給 …）」或「（沒送到）」；以前只記在卡上，要等那格自己看到。還在等別的（`--after`、`--wait`）照舊，輪到時才叫。`kit task say --to <名字>` 找不到那個名字的格子時，會說沒送到。
- **停下來時少誤擋（#377）**：回覆寫了「不用你處理」、或講的是以後的事（「到時…給你決定」「排在最後…」），不再被「要站長做的事掛成題目」擋下；直接要他做的（「要你」「請你」「等你」）照擋。
- **壓縮後自動帶回（#308）**：Claude 壓縮對話之後，kit 把現在查到的「輪到你的行動」「最近三則進度」「這個資料夾還沒推的 commit」交給它；一般開啟不印。
- **訊息送不到還在的格時，記成它的行動（#297）**：`kit task say <任務> --to <格>` 被 hc 拒收（例如 root 的格），就在卡上開一項「回 <你>：…」給它，它看卡就看得到；卡上已經有它沒做完的行動就不另開。
- **行動做完後又被改派，不會讓任務收不掉（#152）**：兩格幾乎同時動同一項時，`kit task done` 以前還當它沒做完；現在跟 `kit task show` 一樣算做完。
- **格關掉、換了位址重開，寄到舊位址的也送得到（#386）**：`kit tab keep`、`kit tab rm` 收掉一格時記下它是哪個 agent（`tabs/.was`）；之後寫著舊格號的行動、等的事、`kit task say --to <舊格>`、`kit task stopcheck` 都算這個 agent 現在的格，`kit tab show <舊格> --json` 也答現在那格。沒有別格接手時不再排進結束的格裡等：說「沒送到」，並改送主管請他改派。這一版裝上以前就收掉的格沒有記到，要自己在 `tabs/.was` 補一行（`<舊格>`、tab、`<agent>`）。只限同一台：別台的卡上寫的 `<機器>/<舊格>` 不會轉。說明頁的資料夾搬到新格後，任務和等你的題目給的說明頁路徑（`--json` 的 `pages`）也跟著指到現在的位置。
- **誰能核准什麼，照清單比（#385）**：`office.conf` 設 `approvers=[<機器>:]<檔>` 後，kit 記卡上的「<sha> 給過」前先看那份清單（每行 `<機器>/<格> <角色> <能核准什麼>,…`；能核准的是卡的頻道，整份檔的 64 碼 sha 算 `setup`）。清單上沒有的格、沒列那個頻道的格、跟送審的格同一個角色、或別的審查格在同一個行動說過要改還沒收掉，都不算，並說是哪一點。沒人列的頻道照舊；沒設 `approvers=` 的照舊。清單在別台時用 `hc file read` 讀，讀不到就用上次的副本。只防認錯，不防冒充：格的位址是自己報的。
- **頻道併進另一個，舊名字還能用（#385）**：`kit channel set <舊頻道> --to <頻道>`（`office.conf` 的 `channel.<舊>.to=`）。之後 `kit task new --channel`、`kit task set N channel`、`kit channel say`／`join`／`leave` 寫舊名字都算新的，並說一句；`kit channel list` 和 `kit status` 的 `channels` 不再列舊的，它做完的任務數算在新的。舊頻道還有沒做完的任務時不給併；`--to -` 取消。`kit channel show <舊>` 照舊看得到以前的訊息。
- **`tests/run.sh` 拿掉了（#372）**：kit 的測試直接跑 Rust 寫的 runner：`cd rs && cargo test -r --test e2e -- [參數]`（`--changed`、`--list`、段名、`-j N` 照舊）；CI 已經直接叫它。
- **`kit sync`、`add`、`rm` 從 agent 的格裡跑時，`/reload-plugins` 真的會執行（#377）**：以前它用那一格的身分送，Herdr 把它包成「某格傳來的訊息」，收到的 agent 只看到一段文字、不會重新載入，每格還多一輪對話。現在照 Kit 面板的做法、不帶格的身分送，直接打進輸入列。
- **`kit task act --help` 附 --wait 每種鍵的例子（#377）**：ci、scratch、review、pr、deploy、ask、on、act、time 各一例。
- **`kit task show` 大卡變短（#377）**：做完的行動超過 10 個時不列出來，只說「N 個做完的行動沒列」；討論串超過 40 則時只列最近 30 則。小卡照舊全印。`--all` 全部印；新的 `--act K`（`--act 8` 或 `--act #8`）只印那一項行動。
- **叫醒通知不再遲到、重複（#377）**：等的事到了、用「通知」級別送的叫醒，現在帶著自己的 key 排隊（要 hc 的 `send --digest` 接受 `--key`，Herdr core 下一版）：同一件事再來一次會取代前一則，不會收兩則；行動在送進去之前已經標做完、或改等別的，kit 會把它撤回，不會在處理完之後才收到。舊的 hc 照舊送。
- **叫醒通知不再遲到、重複（#377）**：等的事到了、用「通知」級別送的叫醒，現在帶著自己的 key 排隊（要 hc 的 `send --digest` 接受 `--key`，Herdr core 下一版）：同一件事再來一次會取代前一則，不會收兩則；同一張卡幾項行動等同一件事、最後都送到同一格（不管是自己開的還是 --agent 派的），合成一則，不會互相蓋掉；行動在送進去之前已經標做完、或改等別的，kit 會把它撤回，不會在處理完之後才收到。舊的 hc 照舊送。
- **`kit task` 打錯只印相關的那段（#377）**：`kit task act --help`、`kit task show` 少參數這類，只印那個子指令的用法（一種寫法一行），不再整段 1,600 字擠成一行；打了不存在的子指令，說「kit task 沒有 X」、列出子指令，拼得很像的會問「是不是 kit task show？」；`kit task 282` 會說要寫 `kit task show 282`。
- **`--wait ask:<格>` 設錯時提醒（#377）**：卡上已經有派給那一格、還沒做完的行動時，提醒「它標完成不算回答」，要等那項做完就改用 `--wait act:#K`（ask: 只認它的回答）。
- **開卡提示不再對 kit 的叫醒跳出來；審查的格說的話沒記成審查時說是哪條沒過（#377）**：「13:44 [#頻道 #N] …」這種 kit 叫醒不算使用者打的字。審查的格在卡上說了給過或要改，卻沒對到在等審的 sha、對到不只一個、或是問句時，說是哪一條、要怎麼寫。
- **等 `on:<名字>` 卻沒人會發，設的時候就提醒，巡邏也列（#377）**：`kit task act … --wait on:X` 時，所有卡上沒做完、自己沒在等 on:X 的行動都沒提到 X，就提醒「沒人會發」，並說給會做完那件事的格加一項「做完跑 kit event on X done」。`kit office patrol` 列出這種等待（`--json` 的 `on_nobody`）。
- **新增行動時列出同卡字面相像、還沒做完的行動（#377）**：`kit task act N "…"` 的字跟同卡某項沒做完的行動很像（數字不同的不算），提醒是哪幾項，並給收掉新這項的指令；還是會記下。
- **收掉行動時問「這項寫的事移到哪」（#377）**：`kit task act N K drop --why …` 的原因沒寫 `#編號` 時，提醒還要有人做就開一項給接手的格，或在卡上說移到哪一項。
- **巡邏列出「等站長答才能收的卡」（#377）**：`kit office patrol` 多一段，列每張卡在等站長答的題、等了多久、有預設的話幾小時後自動照預設（沒有預設的寫「沒有期限：要站長本人答」）；`--json` 的 `jay_close`。
- **Windows 的 kit 只剩新版 kit（kit-rs.exe），舊版 kit.ps1 拿掉了（#291）**：`kit.cmd` 和 Git Bash 的 `kit` 直接跑 `lib\kit-rs.exe`；它不在、壞了或不是裝的這一版，就說要跑 kit 自己留的那份 `lib\install.ps1`（帶 `-Repo`、`-Rev`，裝回同一版；clone 的可能比較舊）裝回來，結束碼 1（不再退回 PowerShell）。`install.ps1` 不再放 `kit.ps1`，舊的 `lib\kit.ps1` 由下一次 `kit sync` 改寫完 hook 後清掉；Git 的 commit 檢查、狀態列、Codex 的守門在少了 kit-rs.exe 時照 Mac／Linux 的做法（commit 放行、狀態列說怎麼裝回、有工具限制才先不准）；kit 已經裝著、這次又放不了 kit-rs.exe 時停下來，kit 維持原樣（`-Quiet`，也就是 `kit self-update` 跑的，照舊交給 self-update 放）。Codex、omp 的 hook 跟 Claude 一樣改叫 `kit.cmd`，下次 `kit sync` 會改寫。
- **`kit self-update` 用要更新到的那一版自己的安裝程式（#291）**：不再用 clone 裡可能很舊的 `install.sh`／`install.ps1`。
- **`kit export-self` 認 kit 原始碼改看 `unix/install.sh` 和 `rs/Cargo.toml`（#291、#372）**：不再靠 `windows/kit.ps1`、`unix/kit`。
- **Mac、Linux 的 kit 就是 kit-rs，bash 的啟動器拿掉了（#372）**：`~/.local/bin/kit` 直接連到 `~/.local/share/agentkit/kit-rs`，舊的 `~/.local/share/agentkit/kit` 由 `install.sh` 刪掉；kit-rs 自己認資料夾、補 PATH（沒有 `~/.local/bin` 時）、叫自己。當掉留下的 `sync.lock` 不用再等 10 分鐘：下一個 kit 看到記的那支已經不在就接手（被 `kill -9` 也一樣）。kit-rs 不在或壞了：Git 的 commit 檢查放行並記到 `unchecked-commits.tsv`（kit 回來後 `kit task stopcheck` 補查），Claude 的狀態列說怎麼裝回，Codex 的守門有工具限制時先不准、沒有就放行；其他指令直接是「找不到指令」，到 kit 的 clone 跑 `sh unix/install.sh` 裝回來。`kit self-update` 到任何新版都一定要先放好那一版的 kit-rs，放不了就不更新、kit 維持原樣（不再「照舊全用 bash」）。`install.sh` 不再需要 bash。
  更新後各台要做：`kit self-update`（這一版要從 `~/src/kit-rs.git` 拿到它的 kit-rs，CI 放好才更新得過去）、再 `kit sync`：它會改寫 Claude、Codex、omp 的 hook（改叫 `kit-rs`，狀態列和 Codex 守門經過 `kit-gone.sh`）和各 repo 的 commit-msg hook（換成 kit 不在時放行的新版）。Codex 的 hook 指令變了，開著的 Codex 關掉重開，在 `/hooks` 按信任一次。開著的 Claude 不用重開。
- **Mac、Linux 的 kit 不再帶 awk 腳本（#372）**：`json.awk`、`yaml.awk`、`mcp.awk` 拿掉了，讀 JSON、YAML 和 `kit new mcp --config` 的貼上都由 kit-rs 自己做（跟 Windows 一樣）。`install.sh` 不再放這三個檔，舊版留在 `~/.local/share/agentkit` 的會順手刪掉；`unix/kit` 認自己的資料夾改看裡面有沒有 `kit` 本身。輸出不變。
- **來源的 `kit.yaml` 寫壞時，`kit check` 算一個問題、`kit push` 停下來不送（#373）**：以前印了 yaml 錯誤卻說「沒問題」、結束碼 0，`kit push` 照送（那時讀不到 `content_hosts`，網址檢查等於沒開）。讀不到的 yaml 檔（權限）也一樣；同一個檔讀幾次都只算一個問題。
- **kit 不再說「看不懂這個輸入」（#372）**：以前留給 bash 接手的怪輸入，現在 kit 自己處理或說清楚是哪裡不行：yaml 寫壞了說是哪個檔第幾行、錯在哪；名字或參數有換行、`kit push` 的檔名有控制字元（tab、換行）或不是 UTF-8，說是哪個值；`state.tsv` 有 kit 不會寫的行，說是哪一行；分頁的 `tab.tsv` 記的資料夾不是完整路徑，說是哪個分頁。`kit outdated --diff` 的名字有 `\` 照字面找，`collect_sources` 的來源資料夾有空白也照常檢查；`kit push` 分支名字超過 40 字的取前 40 個字（不切壞中文字）。都是結束碼 1、什麼都沒改，`--json` 的錯誤碼改成 `bad_yaml`、`bad_name`、`bad_state` 這類（不再是 `odd`）。
- **kit 自己的測試只剩 Rust 寫的（#368）**：舊的 bash／PowerShell 測試（`tests/sh`、`tests/ps`、`tests/lib.sh`、`tests/lib.ps1`）拿掉了；`tests/run.sh`、`tests/run.ps1` 都是編 `rs/tests/e2e` 的 runner 再交給它跑（Windows 沒有 cargo 時用 `KIT_E2E` 給編好的 runner，兩樣都沒有就直接紅）。bash 比對用的金檔搬到 `tests/gold/<段>/`。只影響改 kit 的人，用 kit 的不用做什麼。

## 0.32.52（2026-12-12）

更新後要做：`kit self-update`、`kit sync`（Mac、Linux、Windows）。

- **Mac 上的「編譯要排鎖」不再誤擋（#152）**：只擋 Mac 自己在指令開頭跑的編譯和長測試；寫在字串、heredoc、註解裡的，`grep`、`ps` 的參數，`ssh` 到別台跑的，都不擋。`lockf … mac-heavy.lock` 後面少了 `taskpolicy -b` 的照樣擋。
- **編譯機上跑整套測試要排 `ci-heavy`（#314）**：`ssh` 到編譯機（`ssh home 'ssh …'` 兩層也算）跑整套測試（`tests/run.sh` 不帶段名或三段以上、`full*.sh`、`xargs -P`、`cargo nextest` 沒帶 `-E` 或名字、`pytest -n`），又沒包在 `ci-heavy run` 裡，會被擋下，提示改成 `ci-heavy run --task <這格的卡> -- <原本的指令>`。只跑一兩段、`cargo check`、單一測試檔不擋。
- **任務卡有等級（#355）**：`kit task new … --level 緊急|優先|一般|不急`、`kit task set N level …`，沒寫是「一般」。「緊急」「優先」只有站長和主管能設；「優先」同時最多 3 張，第 4 張會被拒絕並列出那 3 張。任務清單、`kit task stopcheck`、Stop hook 的「先做」、巡邏都照 緊急 → 優先 → 一般 → 不急 排，同等級照時間。CI 或上線紅了沒人等的卡自動是「緊急」，目標超過範圍的卡是「優先」（#305）。`kit task list --json`、`kit task show --json` 多了 `level`（kit api 1.69）。
- **驗收通過不再多開一張空的後續卡（#152）**：站長答「通過」時，等這個驗收的行動直接標成做完；只把其他還沒做的搬到後續卡，沒有要搬的就不開。
- **`--wait ci:next@<repo>`（#152）**：還沒推、不知道 sha 時，等那個 repo 下一個推上去的 commit 的 CI 結果。CI 報結果時加 `--repo <repo>`（`kit event ci <sha> ok --repo agentkit`）就會叫醒。等別格某個行動做完用 `--wait act:<卡>#<行動>`（0.32.42 起就有）。
- **資料夾自己的檔案不再順著連結寫到外面（#291）**：`kit add --dir`、`kit sync` 要寫資料夾裡的 `CLAUDE.md`、`AGENTS.md`、`.mcp.json`、`.claude/settings.local.json`、`.codex/config.toml` 等時，如果它是連到資料夾外面（或連不到）的連結，就停下來說是哪個檔；連到資料夾裡面的照常寫。帳號層級的檔（常是 dotfiles 的連結）照舊。另外 `kit add --dir` 的暫存檔改成「已經有就不寫」，git 錯誤訊息裡的帳號密碼也遮到最後一個 `@`。
- **`kit task show --json` 一定是合法的 UTF-8（#152）**：存到卡上的 hc 訊息過長時，截斷改退到中文字的邊界；舊版切壞的那幾則，`--json` 會用 �（U+FFFD）代替，不再讓 JSON 解析失敗。
- **子 agent 交回前要收掉自己的背景 shell（#152）**：子 agent 交回時，它用背景執行開的 shell 還在跑（沒完成、沒被停掉），又沒在交回報告裡寫為什麼要留，會被擋回去，請它先停掉或說明。中途停下來等自己的背景工作不擋。
- **`hc attach` 開的視窗不再當成 agent（#351）**：`hc ls` 裡的 attach 視窗不算 agent，巡邏不會為它報卡住。
- **巡邏的「同一件事做了 3 次 → 做成機制」不再亂開（#152）**：同一段話 30 分鐘內重送只算一次；行動開給寫了那幾則最多的那格，不是卡主；行動的標題切在句子或標點的地方，不從字句中間切斷。

## 0.32.51（2026-12-12）

更新後要做：`kit self-update`、`kit sync`（Mac、Linux）。Windows 照舊。

- **`kit sync` 的「資料夾自己的」那段改由新版 kit 做（#291）**：`kit add --dir` 加過東西的資料夾，裡面的規則、技能、MCP、外掛、Codex 設定，跟舊版一字不差。到這版為止，`kit sync` 的每一段都由新版 kit 做，舊版只剩把各段串起來。
- **`kit init`、`kit add`、`kit rm` 改由新版 kit 做（#291）**：檢查、寫設定、同步、告訴開著的 agent 改了什麼，跟舊版一字不差。編譯機量：`kit add`、`kit rm` 從約 0.13 秒變 0.02 秒，`kit add --dir` 從 0.08 秒變 0.01 秒，`kit init` 從 0.16 秒變 0.02 秒（不含下載來源）。`--tab`、少見的名字照舊交給舊版；新版做到一半做不了的，把改過的設定放回原樣，交給舊版從頭做一次。
- **資安修正（#291 審查）**：`kit add rule|mcp` 的名字帶 `/`、`\`、`..` 或空白名字，現在直接拒絕（`bad_name`），不會再刪到 kit 自己資料夾以外的檔案（舊版、新版、Windows 都修）。資料夾的 `.agentkit` 如果是連結或資料夾，`kit add|rm --dir` 拒絕、`kit sync` 不讀它，不會順著連結改到別的檔案；寫 `.agentkit` 改成先寫暫存檔再換上。網址裡的密碼帶 `@` 時，訊息裡整段帳號密碼都拿掉；`ssh://帳號:密碼@` 也會被 `kit init` 拒絕。新版 kit 被 Ctrl-C 或當掉時也會放掉 `sync.lock`。
- **巡邏認得 Claude 用量用完（#348）**：用量用完停擺的期間，巡邏不催、不算卡住；用量恢復後叫各格回去看任務板。手機在停擺時和恢復時各推一則通知。
- `kit run`、`kit open` 先不搬：開工具前花的時間大多是同步（已經是新版 kit 在做），搬過來只省約 0.15 秒，工具本身要開好幾秒。

## 0.32.50（2026-12-11）

更新後要做：`kit self-update`、`kit sync`（Mac、Linux）。Windows 照舊。

- **`kit approve`、`kit decisions` 改由新版 kit 做（#291）**：簽核准紀錄的流程、問法、簽章、commit 跟舊版一字不差；少見的格式（例如序號不是一般數字）照舊交給舊版 kit。
- **`kit describe`、`kit new`、`kit tools`、`kit files`、`kit used`、`kit outdated` 改由新版 kit 做（#291）**：Kit 面板每格都會問的 `files`、`used` 從約 0.09 秒變 0.01 秒，`describe --todo`、`tools`、`list` 快 10 倍以上。`outdated --diff` 和少見情況照舊交給舊版。
- **巡邏（#341）**：在等時間到或等某件事的行動不再算卡住；派給已經不在的格（叫不到、機器拿掉了）的事，或在等那格回話的，直接交給主管改派。`kit task stopcheck --json` 多一欄 `asked`：別格在等這格回的事（叫醒 home/t2 用）。

## 0.32.49（2026-12-11）

更新後要做：`kit self-update`、`kit sync`（Mac、Linux）。Windows 照舊。

- **`kit self-update` 改由新版 kit（kit-rs）做（#291）**：換版前四件事都要對才放新版 kit：編出它的 commit、sha256 對得上簽過的核准紀錄、它自己報的版本、這台跑得起來；任何一件不對就不換。核准紀錄驗過簽章後只用驗過的那份內容。新版 kit 自己當掉時，舊版 kit 從頭重做一次，所以就算新版有錯，也一定更新得到修好的版本；安裝中途被殺，也不會同時跑兩次安裝。

## 0.32.48（2026-12-11）

更新後要做：每台（Mac、Linux）`kit self-update`、`kit sync`。Windows 照舊由 kit.ps1 做（kit-rs.exe 也一起更新）。

- **kit tab 全部交給 kit-rs（#291）**：`kit tab show` 的文字版、`kit tab rm`、`keep`、`bind`、`resume` 改由 kit-rs 做，印的字、tab.tsv、記憶、`hc send` 都跟舊版 bash 逐字一樣。編譯機量：`kit tab show` 125 ms→7 ms，`keep`、`rm`、`resume` 都從 30–70 ms 變 7 ms 左右。
- **手機看的「誰在等你」交給 kit-rs（#291）**：`kit agents --open --json`（哪些 agent 開著、哪個在等你回、哪個還在背景跑東西）改由 kit-rs 做，結果跟 bash、kit.ps1 逐字一樣。8 個 agent 時 253 ms→82 ms。
- 到這版為止，`kit office`、`kit channel`、`kit tab`、`kit agents`、`kit agent` 的子指令都已經由 kit-rs 做；特殊情況（例如參數有反斜線）仍交回 bash。

## 0.32.47（2026-12-11）

更新後要做：每台（Mac、Linux）`kit self-update`、`kit sync`。Windows 照舊由 kit.ps1 做這些（kit-rs.exe 也一起更新）。有用核准紀錄（approvals=）的帳號（例如 root），更新後照常 `kit sync` 就好，不用重簽。

- **辦公室指令交給 kit-rs（#291）**：`kit office say`、`report`、`metrics`（含 `--raw`）、`kit channel set`／`join`／`leave`／`say`、`kit tab show`、`kit agents`、`kit agent`（add、rm、delete）都改由 kit-rs 做，寫的檔案、送的訊息、印的字跟舊版 bash 逐字一樣。「新的一句話」送主管、頻道的「站長問」改成馬上送。
- **kit sync 大部分交給 kit-rs（#291）**：CLAUDE.md／AGENTS.md、skill、各工具的 MCP、Codex 的 config.toml、Codex 和 omp 的鉤子、外掛、settings.json、只能透過 kit 的封鎖，還有抓來源（git pull／clone、引用的來源、核准版本）和 `--dry-run`／`--expect` 的清單，都由 kit-rs 做。編譯機量：一次 kit sync 2.9 秒→0.27 秒。還在 bash 的：各資料夾自己的（kit add --dir）、版本紀錄。
- **kit push 交給 kit-rs（#291）**：送出（開 PR 或 push: direct 直接推）、`--dry-run`、`--json` 全部由 kit-rs 做，git 和 curl 的呼叫、印的字跟 bash 一樣。`kit push --dry-run` 128 ms→14 ms。另外兩點：KIT_GITEA_API 是 http:// 時會提醒 token 用明文送出（只提醒，不擋）；上次 push 被強制結束留下的暫存資料夾（裡面有 Gitea token），下次 push 會先清掉（只清自己的、超過一分鐘的 kit-push.*）。
- **核准紀錄更安全（資安）**：驗過 approved.txt 的簽章之後，kit 只用剛剛驗過的那份內容，不再回頭重讀檔案；以前驗完到讀取之間如果有人換掉檔案，可能用到沒簽過的清單。bash 和 kit-rs 都改了，`kit status --json` 的核准清單也是。
- **settings.json 是捷徑時不再寫穿**：dotfiles 把 ~/.claude/settings.json 做成捷徑的話，kit 以前直接改捷徑指到的檔，改到一半當掉會留下壞掉的 JSON（團隊的禁止規則就失效）。現在先寫暫存檔、整份換上去，捷徑留著。
- **kit-rs 當掉時由 bash 補做**：kit sync 的某一段 kit-rs 當掉（或被強制結束），bash 會把那段再做一次並說一聲；每個檔都是整份換上，補做的範圍不會比原本大。上次當掉留下的暫存複本，下次 sync 會清掉（只清超過一分鐘、而且裡面最近一分鐘都沒動過的）。

## 0.32.46（2026-12-10）

更新後要做：每台（Mac、Linux、Windows 都要）`kit self-update`、`kit sync`。Windows 這版起也放新版 kit 的執行檔 kit-rs.exe（核對過 sha256 才用），放不了就照舊全用 kit.ps1。要通知分級，那台的 hc 要是新版；舊的 hc 照舊送，不會漏。

- **巡邏整支交給 kit-rs（#291）**：`kit office patrol` 從頭到尾都由 kit-rs 做，包括每天量一次的辦公室指標、目標數字的讀取（超標開卡、回到上限內 2 小時自動結卡）、印出來的清單和 `--json`。輸出跟舊版 bash 逐字一樣。
- **等站長答題的不算卡住（#335）**：卡上問站長的題，或行動寫了 `--wait ask:<題名>` 在等站長答，巡邏不再把它當成卡住、不再催接的人。「找我的」多一行「等站長 N 題、最久 H 小時」。題被收掉（`kit pending done`）或等的 PR 關了，會叫醒寫那個行動的格，請它重看要不要收掉。
- **通知分級（#305）**：巡邏的提醒、「題目換了」改成彙整送（不打斷正在做事的格）；站長的回答、頻道回覆、開會、站長問改成馬上送。`kit task take`、`done` 會順便更新 Herdr 那格的標籤 `task=`。
- **自動補的行動不再重複（#152 行動 71）**：kit 從「請 X …」自動加的行動，同一格一小時內自己也派給 X，就收掉自動加的那筆。
- **給過只認審查格（#152）**：office.conf 有設 `reviewer=` 時，卡上的「<sha> 給過」「要改」只算審查格說的，別格說的不算。
- **Windows 也用 kit-rs（#291）**：kit.ps1、kit.cmd、Git Bash 的 kit 把 `kit task`（act、say、set、new、list、show、mine）、`kit pending`（add、done、`--json`）、`kit event`、`kit channel list`／`show`、`task stopcheck --json` 交給 kit-rs.exe；換行、找 hc 的順序都照 Windows 的習慣。
- **測試**：hooks 的對照錄檔不再跟著版本號變（升版不會讓 CI 紅）；寫入步驟的對照錄檔重錄過（在舊版 bash 還在、兩版逐字一樣的那一版錄）。

## 0.32.45（2026-12-10）

更新後要做：`kit self-update`、`kit sync`。這版起 `kit task`、`kit pending` 只有新版 kit（kit-rs）在做；`kit self-update` 會先確認這台放得下核對過的 kit-rs，放不下就停在舊版、說原因。

- **舊版 kit 的 `kit task`、`kit pending` 拿掉（#291）**：unix/kit 少了約 1200 行。測試不再兩版比對，改成跟錄下的舊版輸出（sha256）比，CI 少跑一半。
- **kit-rs 不見時的退路**：commit 鉤子照樣放行，記在 `unchecked-commits.tsv`（每行記是哪一格），下次那格跑 `kit task stopcheck` 時補查；`kit self-update` 會把 kit-rs 放回來。

## 0.32.44（2026-12-10）

更新後要做：`kit self-update`、`kit sync`。

- **再多幾個指令交給 kit-rs（#291）**：`kit office mine`（面板的「找我的」）、`kit channel list`／`show`、`kit check`（私人字眼檢查，kit push、new、collect 也用它）、`kit list --json`（面板讀清單，快取有效時）、`kit push --status`（面板每 2 秒問一次）。輸出跟 bash 逐字一樣。編譯機量：`kit check` 3804 個檔 16 秒→0.04 秒、`office mine --json` 0.52→0.05 秒、`channel list --json` 0.34→0.02 秒。
- **hook、狀態列、面板常問的也交給 kit-rs（#291）**：`kit statusline`、`handoff-hook`、`subagent-hook`、`kit status --json`（含 `--lite`、`--fields`、`--since-hash`）、`kit context`、`kit note`（寫進度、`--page`、`--history`）、`kit codex-guard`、`kit hold`、`kit tab list`、`kit channel reply`、`kit push --auto`、`kit sync --hook`（不用同步時）、`kit list`（文字版）。編譯機量：`kit status --json --lite` 0.90→0.05 秒、`kit list` 約 1.7→0.02 秒、`kit tab list --json`（7 格）0.29→0.016 秒。
- **巡邏變快**：`kit office patrol` 最慢的幾段（每格狀態改成同時問、掃全部任務改用 Rust 讀）交給 kit-rs；`hc ls` 從兩次合成一次。
- **子助手停下來等自己的背景工作，不再當成做完**：`subagent-hook` 看對話紀錄，最後沒有交回、又有背景工作沒結束的，記成「暫停」，不叫醒等它的行動（#152 行動 70）。
- **修 bash 的一個錯**：`kit office mine` 沒有 CI 紅燈時，`step` 欄位印成空白而不是 null；兩個 repo 紅時第二個讀錯（awk 的 RS 是列分隔符號，被拿來當變數）。

## 0.32.43（2026-12-10）

更新後要做：`kit self-update`（這版起各台會放新版 kit 的執行檔 kit-rs，核對過 sha256 才用）、`kit sync`。沒有 kit-rs 的那台照舊全用 bash，行為一樣。

- **kit 搬到 Rust（#291）**：這些指令改由 kit-rs 做，輸出跟 bash 逐字一樣，只是快：`kit task` 全部（say、act、new、take、set、done、list、show、mine、page、meet、goal、shot、stopcheck、sendcheck、check-commit，別台的卡也是）、`kit pending` 全部（列表、add、notify、done、answer、undo、sign-message）、`kit event`、`kit office patrol` 的卡片掃描、`kit compact`、`kit ci-template`、`kit usage`、`kit decisions verify`。每輪都跑的（stopcheck、sendcheck 這個每次 Bash 前的鉤子、task say／act）在 unix/kit 一開頭就交給 kit-rs，不先讀完整支 bash：例如 stopcheck 1.27 秒→0.22 秒、task mine 72→7 ms、sendcheck 40→4 ms（編譯機）。
- **`--wait ask:<機器>/<格>` 認得本機在 office.conf 的名字**（#152）：別格寫 `ask:<這台的名字>/<格>` 等這台的某格，那格回答會算到，不再一直被催。
- **測試**（#314）：task 段拆成 12 段同時跑；同一份程式碼已經過的段，重跑時沿用（CI 一輪被停掉再跑，只跑沒過的）。

## 0.32.42（2026-12-10）

更新後要做：放卡片的那台 `kit self-update`、`kit sync`（巡邏在那台跑）。手機和面板要顯示題目的卡名，先看 `kit api` 至少 1.68。要用審查備援的，在那台的 `office.conf` 加 `reviewer=<主審的格>`、`reviewer.backup=<備援的格>`。

- **等別的行動做完：`--wait act:<卡>#<行動>`**（#152 行動 49；同一張卡寫 `act:#<行動>`）：只有那個行動標成做完（`done`）或收掉（`drop`，結果記成 drop）才算到，那格回一句「接了、在做」不算。卡上和 stopcheck 顯示「等 #N 行動 k 做完」。設等待時那個行動已經做完，當下就算到；卡或行動不存在，直接擋下。以前用 `--wait ask:<格>`，那格回任何一句都會把你叫醒。
- **審查卡住換備援**（#275）：`office.conf` 有 `reviewer=` 和 `reviewer.backup=` 時，主審那格停在提示（hc 顯示 blocked）或沒在跑超過 `KIT_REVIEW_STUCK` 分鐘（預設 10），巡邏把派給它、還沒做完的行動改派給備援，在卡上寫一句；主審回來後告訴它哪些改派了。只有 Mac／Linux 的巡邏會做（kit.ps1 沒有看 hc 狀態的巡邏）。
- **送審檔案要對得上**（#275）：`kit task act N "等審" --wait review:<檔案>` 會在送出的那台算檔案的 sha256（前 8 碼），記在卡上（`sent`），並在卡上寫「審的格回『<那 8 碼> 給過』才算過」。審的格只說「給過」、沒寫那串，不算通過。
- **要站長決定的題一定要說是哪張卡**（12/10 站長：「要我決定，至少說是哪個任務」）：`kit pending add` 沒給 `--task <卡號>`、這格也沒接卡，就擋下，說加 `--task <卡號>`；真的沒有卡（例如整台機器的事）加 `--no-task "為什麼"`，原因跟著題目顯示（`kit pending` 列「沒有卡：…」，JSON 最後多了 `no_task`）。有卡的題，`kit pending`、`kit office mine` 和 Herdr／手機的「有一件要你做」通知，題目前面都加「#N 卡名：」。kit 自己掛的題（信任提示、額度用完、Codex hook）都帶 `--no-task`。**別的程式或腳本呼叫 `kit pending add` 的要補 `--task` 或 `--no-task`**，不然會被擋。
- **手機看得到題目是哪張卡**（#283，t56k）：`kit pending --json` 和 `kit status --json` 的 pending，每一題最後多了 `task_title`、`task_channel`：從那題所在的卡讀卡名（改過名就是新的）和頻道，每張卡一次呼叫只讀一次；不在 status 列的那 30 張裡的舊卡也有。沒有卡、讀不到：`null`。kit api 1.68。
- **要站長按的東西不能只放在說明頁裡**（#152 行動 48；12/10 一題說「打開說明頁按裡面的按鈕」，站長從「帶我走」打開是空白頁，裡面的連結 13 小時前就過期了）：`kit pending add` 的「要你按／要你做／要你同意…」，選項只有「做好了」（或沒有）、唯一的做法是 `--page`、沒有 `--step … --open <網址>`、題目裡也沒有連結的，擋下並說「把要他按的連結做成 --step "…" --open <網址>，不要叫他去說明頁裡找」。`--by-hand "為什麼"` 照樣放行；「要你看」（頁面本身就是要看的）不擋。

## 0.32.41（2026-12-10）

- **Mac 停機的時間不算卡住**（#286：12/10 03:10 Mac 當機，停在開機登入畫面 8 小時，回來時 16 張卡全被算成卡住）：`kit office patrol` 每次跑都記一下時間（`patrol.beat`）；兩次之間隔超過 30 分鐘（`KIT_DOWN_GAP` 秒），就把那段記進 `down.tsv`。之後判斷「很久沒有動靜」「派了沒人動」「等的事過了預計時間」「問的事還沒回」「會議等回覆」時，扣掉那段時間，等待的預計時間也往後延。等到某個時間（`--wait time:`）的照舊到時間就叫。
- **Mac 上的編譯和長測試要排鎖、只用省電核心**（同一次當機的原因：半夜幾個 build 和測試一起跑，沒風扇的 Mac 過熱、WindowServer 120 秒沒回應）：Claude 的 PreToolUse hook 在 macOS 上擋下沒套 `lockf -k ~/.cache/qt-app/mac-heavy.lock taskpolicy -b` 的 cargo build/test、gradle、xcodebuild、`npm run build`、pwsh 跑 tests/、`tests/run.sh`、`node tests/…`，說怎麼改。只寫在字串裡的（例如 grep "cargo build"）不擋。

## 0.32.40（2026-12-10）

更新後要做：每台 `kit self-update`，再 `kit sync`（放卡片的那台一定要，巡邏在那台跑）。電腦 Kit 面板和手機改用 `kit status --json --lite --with patrol,mine --since-hash <上次的>` 一支拿齊（先看 `kit api` 至少 1.67）。0.32.39 沒有單獨出版，它的內容在這版最下面。

這版是 12/10 各格在 #152 回報「機制哪裡卡卡的」做的：

- Mac 從 ssh、`hc exec`、排程跑 kit 用的是內建 bash 3.2：有新版 bash（`/opt/homebrew/bin/bash`、`/usr/local/bin/bash`）就自動換它重跑，不會再因為 3.2 讀不懂某一行連自動簽章都壞（#269）。
- 手機和面板的資料變小、變少次：`kit status --json --lite` 做完的行動只留編號、前 80 字、誰、等哪些、做完了（這台量到 293 KB 變 162 KB）；`--since-hash` 內容沒變就只回一行；`--with patrol,mine` 一次帶上巡邏和「找我的」，不用每 5 秒叫三支。
- `--wait time:` 收人看得懂的時間：`time:15:30`、`time:明天 09:00`、`time:12/10 15:30`、`time:2026-12-10 15:30`（這台的時間）；卡上和 stopcheck 也顯示成「time:12/10 15:30」，不再是 Unix 秒（t1cy、t6f）。
- 改了一個行動的等待，舊的叫醒會從寫那個行動的格撤掉，不再照舊時間叫一次（t1cy）；行動已經做完，晚到的事件只記在卡上，不叫醒（t1d #234 行動 26；之後又紅了還是會叫）。
- `--wait ask:<名字>` 設的當下就檢查：不是待答的題、也不是叫得到的格或 agent，直接擋下，告訴你可能是哪個；這台的格顯示成 `ask:<這台>/<格>`（t1j）。
- 題目被撤跟答了分開：`kit pending done` 沒回答就收掉，等它的行動不叫醒（停下來時 stopcheck 會列「等不到」）；換題用 `kit pending add … --replaces 舊題名`（或題目寫「取代 舊題名」）：舊題收掉、等它的行動改等新題、告訴掛舊題的格（t1d6、t1d、home/t1）。
- `--proof` 超過 300 bytes、`kit task say` 超過 1500 bytes 不再整個拒絕：卡上存前面一段（結尾「…（全文另存）」），全文另存成卡上下一則，印一行說截了（t10v、t6f、t1p、t2）。
- `kit task say --to` 可以給好幾格：`--to t1d --to home/t2` 或 `--to t1d,home/t2`，卡上一則、每格送一次（t1d6）。
- 同一件事不再收兩則：剛用 `kit task say N --to <格>` 說過的話，10 分鐘內又用 `hc send <同一格> "[#頻道 #N] 同一段"`，hook 擋下說「已經用卡片送到了」；`hc send` 給別台的格時提醒「送不到就改用 kit task say N --to <它>」（hook 看不到 hc 的結果，只能先提醒）。只看放在這台的卡（t4yj、t1d6、t1cy、t10v、t1p、t18、t1j）。
- `kit task list --state done --since 2h`：看兩小時內收了哪些卡（t4yj）。
- `kit task show` 把分工會議「不歸我」那類回覆收成一行「N 則分工會議回覆」，列出會議結論；`--all` 才全列（t1cy）。
- `kit pending add` 成功時只印剛加的那題；`kit pending list` 等於 `kit pending`；用法打錯只印那個子指令的用法（t1d6、t10v）。
- commit-msg 鉤子：`Task:` 那行寫錯（例如 `Task: #2 (x)`）直接說要寫成 `Task: N`；不在最後一段時說「Task: 要放在最後一段（跟 Co-Authored-By 同一段，中間不要空行）」（t6f）。
- `kit event on <名字> done` 沒有行動在等時，列出卡上正在等的 `on:` 名字，拼錯一眼看得出來（t1p）。
- 這台 kit 比簽過的最新版舊時，`kit note` 和 `kit task stopcheck` 多一行「這台 kit 0.32.33，最新 0.32.38：kit self-update」（t1d6）。
- root 的格（`sudo -u jay kit note`）寫得了進度：別的使用者的 agent 用 ps 看還在不在；`kit note … --tab <格>` 指定是哪一格（home/t2）。
- 「找我的」（`kit office mine`）的「卡住」只放跟站長有關的卡（要你答、要你驗收、你開的），內部卡卡住照舊給主管巡邏；每個沒做完的行動都在合理地等（時間還沒到、在等 CI／審查／回覆／別的行動做完）就不算「很久沒有動靜」（站長 01:18 截圖 #77、t1cy）。
- 測試：檢查沒過時，超過 400 字的值另外整段寫到暫存資料夾的 `kit-test-vals/`，印出路徑（t18）。

以下是 0.32.39（沒有單獨出版）的內容：

- 站長驗收題按「通過」，那張卡當下就收掉，不會再因為別格還沒做完的後續一直顯示「卡住」、佔著站長首頁。卡上別格還沒做完的行動，自動搬到新開的「#N 的後續：…」內部卡（同頻道、同一個人、同樣內容、同樣在等的事），原卡寫一句搬到哪；被搬的格會收到新的行動編號。按「要改」不動（#259，站長 12/9 23:15 截圖）。
- 巡邏看到掛超過一天的「要你做」題，沒有步驟、沒有連結、沒有說明頁的，叫出題的那格補一個按了就打開的連結或步驟，不用做了就收掉；同一題一天只叫一次（#259，站長 12/9 帶的走裡前三題都是三天前的「要你做」，不知道怎麼做）。
- 出題的格收到「站長不知道怎麼做」時：用同一個題名重掛一次，加上 `--step`／`--open`（kit pending add --id <題名> …），或 `kit pending done <題名>`。

- 等某一格回（`--wait ask:<格>`）：只有那一格自己標做完才算它回了；別格（或你自己）把它的行動收掉、併進別項，不再誤叫醒等它的人。
- 修好 Mac 內建 bash 3.2 讀不懂的一行（0.32.38 在 Mac 從 ssh 或排程跑會語法錯誤、kit sync 失敗）。
- `kit channel show --json`：每則訊息多一個 `tab`（是哪一格說的），面板照格子顯示 Herdr 現在的名稱，不用猜。

## 0.32.38（2026-12-09）

- `kit pending add`：題目寫「回『可以』就做」「回「換」」這種要站長回某個字的，那個字自動變成第一顆按鈕，不再出現對不上的「做好了／你自己決定」；給了 `--choice` 也排在最前面，已經有就不重複。
- 更新後不用做什麼。

## 0.32.37（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。手機 App 和電腦版 Kit 面板要顯示截圖：先看 `kit api` 至少 1.66，讀 `kit task show N --json` 的 `shots`，圖用 `kit task shot N <名字>` 拿。

- 新（kit api 1.66）：截圖可以放到任務卡上。`kit task act N K done --proof … --shot 圖檔`、`kit task say N "…" --shot 圖檔`（可以給好幾張），只收 png、jpg、jpeg、webp、gif，一張最多 5 MB。圖存在放卡片的那台（卡在別台時跟著指令一起送過去），`kit task show` 在那個行動或那句話下面列「截圖：<名字>」，`--json` 最後多了 `shots`。`kit task shot N <名字>` 印出那張圖（base64，或 `--path` 印路徑），手機和電腦版都用它（#234，站長問截圖能不能在卡上看到）。附圖前遮掉金鑰、帳號號碼、個資畫面；kit 不檢查圖的內容。
- 修：CI 重跑同一個 sha 時，等得到重跑的結果。那個 sha 之後又排上（queued、running）就照常等；重跑還沒排上時用 `--wait ci:<sha>@next`，只等下一次結果，之前的紅綠不算。等一個已經紅了的 sha，kit 會提醒可以用 `@next`（#261，手機那格等 54cf9a0 重跑，kit 說「已經紅了不用等」）。

## 0.32.36（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。App 和手機開卡時加 `--by-owner`（先看 `kit api` 至少 1.65）。

- 新（kit api 1.65）：每張任務卡多兩個欄位 `for_you`、`for_you_why`，說這張卡跟站長的關係：有題要你答（`ask`，「有 1 題要你答」）、要你驗收（`accept`）、你開的（`opened`）、不用你做事（`none`）。`kit task list` 的文字版，跟你有關的卡前面加「【要你驗收】」這類說明（#259，站長在卡片清單看到內部修東西的卡，問「這卡我是？」）。
- 新：`kit task new --by-owner`、`kit office say --by-owner`：App 和手機替站長開卡時加，卡就記成「你開的」。舊的卡：開卡那一行沒有 agent 也沒有格子的也算你開的（kit 為事件、目標數字、找根因自己開的卡除外）。
- 新：巡邏時，跟站長無關的卡（不用你做事），行動全部做完超過 2 小時、沒寫怎麼驗證、也沒有還沒答的題，就自動收掉，證據寫「自動收：行動都做完 2 小時，#1 …」，不叫醒站長。有寫怎麼驗證的照舊留給主管（#259）。
- 修：審查的人在卡上說的話，「退一點，改好我就給過」以前被當成給過，「審過，退一點」什麼都沒記。現在話裡有「退」「不能放」「先別」「別合」「不要合」「改好」「再改」都算要改（先看要改的字，再看給過），「b870cff 給過」照舊算給過（#234）。

## 0.32.35（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 新（kit api 1.64）：在卡上說「等 home/t2 審」「等 t12 回」「請 t2 …」「給 t2 審」，那一格卡上又沒有還沒做完的行動，kit 自動幫它加一個行動（內容是那句話），印「（已補給 home/t2 的行動 #k）」，`kit task say --json` 多 `auto_act`。自己說自己、`--kind notice` 不加（#257，今天一個要 home/t2 審的 PR 只寫成一句話，放了 15 小時沒人叫它）。
- 改：行動在等某一格回（`--wait ask:<格>`），那一格之後在卡上說過話，卡的「卡在哪」改寫「home/t2 21:12 回了：<前 40 個字>」，卡住從它最後說話算起，不再只寫等了多久；那一格自己的行動標做完，等它的行動就算到了、叫醒等的人（#257）。
- 改：事件沒有行動在等（例如 PR 12 小時沒動的 stale），除了記在卡上，也叫醒接這張卡的格；`pr` 事件的說明裡寫了格（例如「審查 home/t2」）也叫它，說是什麼事、要怎麼處理。同一個事件同一格 2 小時內只叫一次；CI 綠不叫（#257）。
- 新：kit 為事件開的卡（CI 紅沒人等，交給主管的那種），之後 kit 自己記到的事件顯示 PR 已經合併或上線、或 CI 綠了，卡上又只剩 kit 派的那一項：自動收卡，證據寫「PR #N merged 21:12（自動收）」。事件進來時、開卡當下、巡邏時都會看；不連 GitHub，只看 kit 自己的事件紀錄。這種卡不再被巡邏一直丟給主管（#258）。
- 改：測試開頭清掉呼叫的人所在格的 `KIT_TAB`、`HC_TERMINAL_ID`，在 agent 的格子裡跑測試不會再有十幾個假的失敗。

## 0.32.34（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`；開著的 Claude 不用重開（Stop hook 每次都跑新的 kit）。

- 新（kit api 1.63）：`kit pending add … --then "按了之後會怎樣"`：一句白話，跟題目存在一起。`kit pending` 多一行「按了之後：…」，`kit pending --json`／`kit status --json` 每題最後多 `then`，`kit office mine` 也有；有 `tasks=` 時一起轉到放卡片那台。kit 自己掛的題（格停在信任提示、Claude 用完額度）也寫了按了之後會怎樣（#256）。
- 新：要站長答的題一記下，就在存題目的那台寫一則 Herdr 通知 `notice.kit-ask`（「有一件要你做」，內容是題目，附卡號和題名），手機和 Herdr 從同一個地方提醒；`--fyi` 的不寫，沒有 `hc` 就略過（#256）。
- 改：Claude 停下來時（`kit task stopcheck --hook`）看它最後一段話：列了兩個以上還沒答的題名，或只丟一個題名沒說清楚，就擋一次，請它一次帶站長做一件（這是什麼、在哪裡按什麼、按了之後會怎樣）；話裡要站長做事或決定，這一格卻沒掛題，也擋一次，請它用 `kit pending add … --then …` 掛成題目，App 才能一題一題帶站長做。同一段話只擋一次，讀不到對話紀錄就不擋（#256，站長：大家停在一串題名上，看不懂也不知道去哪按）。

## 0.32.33（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 新（kit api 1.62）：`kit push` 一邊送一邊記下做到哪一步（`~/.config/agentkit/push/<來源>.json`）：列出要送的檔案、跑 kit check、看 remote、commit、推到哪裡、開 PR，跑很久的步驟也會一直更新時間。`kit push --status [--to 來源] --json` 只讀這些紀錄（不跑 git），45 秒沒動靜或 kit 已經不在就標 `stalled`。手機和面板按「送出」後可以每 2 秒問一次，看到真的進度，不會再停在一條不動的「1/3」（#252）。
- 新：`kit push --auto`：把 agent 留在來源裡、還沒送的改動自己送出去。10 分鐘內改過的（可能還有人在改）、正在送的、在等站長放行檔案的先不送，kit check 不過或 commit 被擋下的也不送，每個都說原因；什麼都不替站長同意。最多 10 分鐘跑一次（`--force` 不管這個）。Claude 停下來時 kit 自己在背景跑它，不等、失敗也不影響（紀錄在 `~/.config/agentkit/push/auto.log`）（#252）。

## 0.32.32（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 改：`kit pending done` 收題時，卡上的事件寫是誰收的（格、agent 名字；不是在格子裡收的寫「面板、手機或終端機」），不會再有題被收掉卻查不到是誰（#251）。

## 0.32.31（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 改：巡邏的「派給叫不到的格」不再誤報：行動在等站長回答的題（`--wait ask:<題>`）算等站長，不算要叫醒的格；一格叫不到要連續超過 10 分鐘（前一次巡邏就叫不到）才列，格重開的那一下不算（#249）。

## 0.32.30（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 改：agent 在終端機直接跑 `claude plugin install`、`claude plugin marketplace add`、`claude mcp add`、`codex plugin add`、`omp plugin|skill install`，kit 的 hook 會擋下，告訴它改走 kit（`kit collect`、`kit add`、`kit new mcp`）。只是在字串裡提到（例如 grep）不會擋。起因：12/9 有一格直接裝了兩個外掛，每個開著的 Claude 都停下來問要不要開（#246）。

## 0.32.29（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 改：掛給站長親手做的題（有 `--step`、`--say`，或「要你做」開頭）要簡單：超過 2 步、要他貼指令（`--copy`、`--say`）、或要他限時貼回（「秒內」「貼回」），會被擋下，請改成一個連結或一個按鈕，指令在背景跑、做好了用 `--check` 偵測。真的只能他親手做的，加 `--by-hand "為什麼"`。kit 自己掛的「要你按信任提示」「額度用完換帳號」已經帶 `--by-hand`（#248）。

## 0.32.28（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 改：`kit pending`（和 `--json`）變快：題目掛在哪張卡、那張卡是不是目標卡，改成開頭查一次，不再每一題各開好幾個小程式；空的欄位也不再另外開。Mac 上 25 題從約 1.7 秒變成約 0.7 秒，輸出一字不差（站長 12/9：面板按了要好幾秒才有反應，#247）。

## 0.32.27（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 修：在 Mac 收卡（`kit task done`），卡上等過兩種以上的事時，會印出一行 awk 錯誤，還在排隊的叫醒訊息也沒清掉。Mac 內建的 awk 不收含換行的參數，現在改用環境變數傳。

## 0.32.26（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 改：commit 的 `Task: N` 要放在訊息最後一段（跟 Co-Authored-By 這類尾行同一段，中間不空行），不然 commit 會被擋下。之前空一行的寫法 git 不認，CI 和 kit 就讀到別的卡號（CI/CD 面板把 #152 的改動標成 #240；#211）。

## 0.32.25（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

（#152 12/9：交易測試授權站長找不到，四個漏洞一起補）
- 改：「要你做」的題一定要寫怎麼做：`--step`（要打的 `--copy`、要開的 `--open`）、`--say`、說明頁，或題目裡有連結；都沒有就擋下。
- 改：掛題時列出這一格還沒回的其他題，同一件事掛了兩題就收掉一題（tradetest-auth 和 key-tradetest-link 是同一件，沒人發現）。
- 改：`kit task done` 收卡時，卡上還沒回的題跟著收掉（驗收題留著）；題目堆到 27 題就是舊的沒人收。
- 改：`kit task done` 收卡前，列出站長在卡上說過的「也要、一定要、還要、務必…」，要加 `--met`（每一項都做到了）才收（#205「帳務也要對好」沒進完成條件，差點算完成）。

## 0.32.24（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 新（kit api 1.61）：任務卡的 JSON 多一個 `stuck_you`：`stuck` 那句卡住的地方是不是要站長處理（那個行動沒人接，或在等站長回答的題）。Kit 面板和手機只在這時候用橘色寫「卡在」，等 CI、等別格就寫「在等」（#240：站長看到「卡在 行動 #1 等 CI」以為要他去處理）。

## 0.32.23（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 新：巡邏（`kit office patrol`，Kit 面板的計時器在跑）看到有格的 Claude 用完額度（Herdr 顯示 error、「hit your … limit · resets …」），掛一題「要你知道」列出是哪幾格、什麼時候恢復，附換帳號的步驟；名單變了重掛，都恢復了自己收掉（#236：12/9 三格停了好幾小時沒人知道）。只有 macOS、Linux 的 kit 巡邏。
- 改：`--proof` 證據不足的提醒，同時記一行到 `notes/tasks/proof-warn.tsv`（時間、卡、格、原因、證據原文），量一天被提醒幾成、是什麼，再決定要不要改成擋下（#79）。
- 改：卡上同一輪 CI 的「排隊中」「在跑」事件通知，後面有同一個 commit 的新消息就不再顯示；結果（綠、紅）每一則都留著。`kit task show` 的文字和 `--json`（Kit 面板、手機）一起變短（#171）。
- 快：`kit status`、`kit task list` 這類只看沒做完的卡的指令，先用一次很快的掃描把做完的卡拿掉再算（241 張裡 153 張做完），`kit status --json` 在 Mac 從約 1.7 秒降到 1.1 秒（#51）。

## 0.32.22（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 修：`kit tab resume` 從 Herdr 分頁裡跑時，打進去的那行被 hc 包上 `<hc from=…>` 外框，shell 把開頭的 `<` 當成指令，整行失敗。現在送那行時不帶 `HC_TERMINAL_ID`（macOS、Linux、Windows 都會撞到，#223）。
- 修：Windows 上 Claude 最後說的話是空的或只有一個字時，Stop hook（`kit task stopcheck --hook`）丟「The property Count cannot be found」，Claude 顯示 Stop hook failed（0.32.x 的 said 帶進來的，#171）。
- 改：已經做完的卡再加行動（`kit task act N "…"`），卡自動改回 doing，卡上和終端機都說一聲（#223：卡被收了、後面還有三個行動沒人看到）。
- 修：Claude 在信任題選「不用信任直接開」後會重開自己，變成兩層 claude，kit 就沒把對話記進分頁的 tab.tsv，`kit tab resume` 回 no_session（t18 在 win-build 查到）。現在往上連續的 claude 都算（兩版 kit，#223）。
- 改：`kit task say／act` 的 `--to`（`--agent`）給兩次會直接報錯；以前只送給最後一格，前面的默默漏掉。要告訴幾格就分開跑（#150 巡邏時發現）。

## 0.32.21（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 修：Windows 上 `kit tab resume` 打進分頁的那行改成 `Set-Location -LiteralPath '<資料夾>'; if ($?) { kit open claude … }`。0.32.19 打的是 `cd '<資料夾>' && …`，Windows 內建的 PowerShell 5.1 不認得 `&&`，整行語法錯、接不回對話（#223）。macOS、Linux 不變。
- 修：題目開頭是「驗收」的，就算內容提到「不能審自己的 PR」也照常掛上（0.32.20 把說明這個功能的驗收題也擋掉了）。真的在問站長放行自己 PR 的照樣擋。

## 0.32.20（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 新：掛在目標卡（`kit task goal`）上的題，算成「卡住」排在最前面（`--json` 的 `blocking` 是 true，Kit 面板和手機跟著排前），`kit pending` 多一行「擋住目標：#N <卡名>」（#224：擋住站長要的紙上下單的那題，跟其他題混在一起好幾小時）。
- 新：`kit pending add` 的題目在講「不能審、放行自己開的 PR」時擋下（錯誤代碼 `self-review`），告訴它請別格開同一支 PR，不要問站長（#224：#5676 掛「等站長親口」好幾小時，其實請別格重開五分鐘就解）。

## 0.32.19（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 修：`kit tab resume`（kit 改了要重開時的自動接回）在那一格打的是 `cd '<上次跑的資料夾>' && kit open claude … --resume <對話>`，不再看那格的 shell 剛好在哪（#223：home/t1h 的 shell 回到家目錄，Claude 停在信任提示，預設「No, exit」一按 Enter 就退出，接回失敗）。上次的資料夾是家目錄或已經不在，就照舊不加 cd。

## 0.32.18（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 修：卡在信任提示的那題也抓「接著舊對話重開」的格：輪數不是 0，但 hc 說它停在 trust this folder（#213：home/t1h 在家目錄重開，第 1193 輪停在信任提示一個多小時，0.32.16 只看第 0 輪沒抓到）。對話中途要你允許其他事的提示不算。

## 0.32.17（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 改：卡在第一個提示的那題（0.32.16）：`kit office patrol` 看到有格的 agent 開起來就停在第一個提示（hc 說 blocked、turn 0，多半是 Claude 的「信任這個資料夾嗎」）超過 3 分鐘（`KIT_STUCK_MIN`），自動掛一題「要你按：<機器/格> 的 <agent> 停在第一個提示…」，附步驟：在任一個終端機貼上 `hc attach <格>`（可複製）、選 Yes、按 Ctrl+\ 離開（背景開的格沒畫在畫面上，hc 記的位置是它的上層格，所以不叫人去點）；那格動了或關了，題目自動收掉。hc 認得的每台都看（#213：home/t1p 背景開，停在信任提示一個多小時沒人看到）。

## 0.32.16（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 新：`kit office patrol` 看到有格的 agent 開起來就停在第一個提示（hc 說 blocked、turn 0，多半是 Claude 的「信任這個資料夾嗎」）超過 3 分鐘（`KIT_STUCK_MIN`），自動掛一題；那格動了或關了，題目自動收掉（#213）。

## 0.32.15（2026-12-09）

更新後要做：每台 `kit self-update`，再 `kit sync`。

- 新：`kit pending add --task N` 時，那張卡上已經有一題開頭標籤一樣（第一個「：」前面，例如「驗收」「要你按」「要你同意」）而且還沒答，就不再掛第二題，印出已經有的那題名字（exit 0，掛題的程式照常往下）。要等它就 `--wait ask:<那題>`，要換內容先 `kit pending done` 再掛（#152：#177 的驗收、home/t1p 的信任資料夾都被兩格各掛一題，站長看到兩次）。

## 0.32.14（2026-12-08）

更新後要做：每台 `kit self-update`，再 `kit sync`（Claude 的 SubagentStop 鉤子）。

- 修：開卡時分工已經派好，頻道裡那則「開工：…。分工：…」是公告，不是問題：不再算「還沒回」，巡邏不列、面板不標（#198：#herdr #101～#108、#qt-app #71 #72 被列成沒回好幾小時）。
- 新：沒人接的卡，派給某格的行動被那格標做完（含 drop）或掛 `--wait`，kit 就記成那格接了（卡上多一行 take，狀態變 doing），說一行「這張卡還沒人接：記成 X 接」；別格標的不算（#198，站長：#158 t1d 做了 8/10 卻顯示沒人接）。巡邏「開 4 小時沒人接交主管」也不再交：卡上還有派給某格、沒做完的行動，或是目標卡（有負責格），就不算沒人接（12/9 01:5x 一次誤交 6 張給主管）。
- 新：「要你做」的題目變成步驟卡＋「做好了」，kit 自己檢查做好了沒（#198，站長：#177 做了畫面還在，不直覺）。`kit pending add … --step … [--copy … --note … --open …] --check "命令" [--check-what "…"]`；答「做好了」先跑檢查，沒過回「還沒好：原因」、題目留著；巡邏每 5 分鐘也檢查，過了自己收題、叫醒等的行動。`kit pending done` 也會叫醒等這題的行動。Kit 面板和手機照 `steps`、`check`、`check_result` 畫（t56k）。
- 修：kit.ps1 巡邏叫醒停著的格時，hc 回的資料少了 `status_ms` 就整個巡邏報錯（2dc186a 的 Windows 紅）。
- 新：`kit task act N K drop --why "為什麼不做"`：行動不做了要寫原因（#185，站長：不能隨便亂收掉）。原因拿掉標點和「不做、算了、沒必要」這類字後太短就擋下；收掉時一定通知寫這項的格和接卡的格，`kit office report` 列出昨天收掉的行動和原因（JSON `dropped`）。記成 proof「不做：<原因>」的做完，等它的行動照樣醒。
- 新：巡邏叫醒停著的格（#185，站長：大家都在等 CI，沒人動）。放卡片那台的 `kit office patrol` 看到某格停著（hc 狀態 done／idle）超過 30 分鐘、卡上還有派給它又沒在等東西的行動，就用 hc 叫它（列最多 5 項，做完標 done、不做用 drop 收、要等掛 --wait）；一小時最多一次，叫兩次還沒動就交給主管改派。時間：`KIT_HELD_IDLE`（秒，預設 1800）。
- 改：停下來前的檢查（stopcheck）更難混過去（#188，t1d6 回報）。等 `ask:<名字>` 的行動，名字不是現在的待答題、不是這張卡上問過的題、不是哪一格、也不是認得的 agent（各格綁的、主管、頻道負責人），就列出來「等不到」；等的事到了的行動排最前面，寫「先做（等的到了）」；已經到了又改等別的，卡上記一行「行動 #K 等的 X 到了，改等 Y」；擋下時的說明多列兩種等法：`on:subagent-<Agent 工具給的 agentId>`（背景助手做完自動到，原本就有）、`on:<名字>`（背景 shell 指令後面加 `; kit event on <名字> done`），並說不要拿 `time:` 當佔位。
- 改：卡片 JSON 的 `stuck`（卡在哪一句）把等的寫成人話，跟 Kit 面板同一套：「等 CI 6b3639d」「等 t9 回」「等你回答」「等 #1 做完」，不再露 `ci:<sha>` 這種原始鍵（#171，t56k：手機和電腦直接畫這句）。
- 新：`kit event ci|scratch <舊 sha> merged --into <新 sha>`：分支 rebase 或 force push 換了 commit，等舊 sha 的行動自動改等新 sha（預計 60 分鐘），卡上記一行「等的 ci:舊 換成 新」；新 sha 已經有結果就當場算到了（#188，t1d6：rebase 後都要手動改等的鍵）。`--into` 只給 ci、scratch 的 merged。app-ci 的 scratch 換 sha 時送（app-ci 436）。
- 改：CI 回報「還在排隊」（queued）跟「跑起來了」（running）一樣，預計時間從那時重算，不算逾時（#188：排在別人後面不是遲到）。
- 新：巡邏把開了 4 小時都沒人接的卡交給主管（#185）。放卡片那台的 `kit office patrol` 看到還沒做完、沒有任何格接著（沒人 take，或接了又放）的卡，開了超過 4 小時，就記成主管接、用 hc 告訴它「派給該做的格，或不做了收掉」；接了就不再重複。時間：`KIT_TAKE_AGE`（秒，預設 14400）。
- 新：卡上最後一項行動標做完時，叫接卡的格收卡（#185：三張卡行動全做完卻掛了一天沒人收）。`kit task act N K done` 做完的是最後一項，就用 hc 告訴每個還接著這張卡的格「行動都做完了（最後一項 #K：…）：照卡上的驗證驗過就 kit task done N …，還有事就加下一項」，卡上記一行 notice；標的就是接卡的那格，直接印這句。
- 新：`kit task act … --agent` 指到只有 shell、沒有 agent 在跑的格（hc 看前景程式是 bash、zsh、pwsh 這類）就擋下（`usage`）：「那格沒有 agent 在跑，派了沒人做：改派別格，或先在那格開 agent」（#185：派給 svc-gpu/t18 的行動放了一天）。查不到那一格、沒有 hc：照收。
- 修：commit 寫 `Action: K`，CI 送事件時又帶了 `--task N`（app-ci 都會帶）就不會自動標 done。現在帶 `--task N` 也讀 commit 的 `Action:`，只要 commit 的 `Task:` 就是 N。
- 新：巡邏自動開「找根因」的卡（站長：巡邏看到卡住，卻沒人問為什麼）。放卡片那台的 `kit office patrol` 發現同一個頻道有 3 張以上的卡卡住超過 4 小時（不算等站長答的題），就開一張「根因：#頻道 的 N 張卡卡住…」，派一個行動給主管、叫醒它：找共同原因、改成機制，`--proof` 附改了什麼；一個頻道開一張，卡沒做完前不再開，做完 12 小時內也不再開（`notes/tasks/rca.tsv`）。張數和時間：`KIT_RCA_MIN`、`KIT_RCA_AGE`（秒）。
- 新：說明頁和設計稿掛在題目和卡上（#180，站長：題目旁要有按鈕看設計稿；頻道裡大家要看得到同一份，不要誤解）。`kit pending add … --page 檔案`、`kit task say N … --page 檔案`（可多個），話裡寫「說明頁 <名字>」kit 也自己找 agent-page 的同名頁；`status --json` 的 pending 和卡的 JSON 多 `pages`（`{path, url, title, machine}`；`--page` 給網址時 `url` 有值、`path` 是 `null`，面板用瀏覽器開，t56k）。卡上有別台的格時，kit 用 `hc put` 把頁送過去，話後面附它在那台的路徑。
- 修（資安，#177，t1h 找到）：`kit pending answer --sig` 以前只在這台有 `~/.config/herdr-app/sign/pub.txt` 時才驗，放卡片的那台沒有這個檔，所以隨便一串（例如 `AAAA`）都收下、寫進 decisions.log、叫醒等的行動。現在有 `--sig` 一律驗，都在寫紀錄之前擋：沒有 root 釘住的公鑰 `no-pub`（只認 `/etc/herdr/decision-sign.pub`，要是 root 的、這個帳號寫不進去；Herdr App 的 pub.txt agent 寫得到，不算，t1h）、沒辦法驗 `no-verifier`、簽的時間跟現在差超過 10 分鐘 `stale-sig`（同一個簽章不能拿來答重出的同名題）、對不上 `bad-sig`。公鑰檔可以一行一把（Mac 的、手機的），哪把對都算；`kit decisions verify` 的 `--pub @檔案` 也是一行一把（以前兩把會接成一串，整個不能驗）。「要在 Mac 按指紋簽」改成「要按指紋簽（手機或 Mac）」。
- 新：`kit office mine [--clear 編號 | --cleared] [--json]`「找我的」：等你答的題、要你自己做的事（在某格說一句、簽章、沒選項的）、CI 紅、卡住的卡（同一張卡只列一則）一份清單，加上首頁數字方塊要的數（最久、逾期）和每個頻道的「等你 N、卡住 N」。Kit 面板和手機用同一支；滑掉的寫回 kit（`--clear`），換台還在。別台轉到放卡片那台跑（api 1.60；卡 #171）。
- 新：Claude 的 Stop 鉤子把這一輪最後說的一句（有問句挑問句，跟 `kit agents --open` 同一套）用 `hc report idle --said` 存在那一格，`hc get/ls --json` 的 `said`、`said_ms` 看得到（要 core 有 `--said` 的版本；舊的 hc 不收就算了）。辦公室「進某一格」的整頁摘要用它（卡 #171）。
- 新：任務卡的 JSON（`kit task list/show --json`、`kit status --json` 的 `tasks`）多了 `said`：格子自己說的最新一句，不算 app-ci 這類程式的通知和巡邏。卡片清單第二行用它，不會被機器通知蓋掉（卡 #171）。
- 新：`kit office mine` 加「回你」（你在 App／手機答了題之後，別格在那張卡上的回話）和 CI 紅在哪一步（`step`，首頁 CI 方塊寫）。
- 修：巡查把「前面的行動做完了、自己在等事件（例如等站長放行 `--wait ask:`）」的行動也報成「等的行動都做完了還沒開始」；它在等，不算沒開始（#152 行動 12 被報了 2 小時）。
- 改：`kit --version` 後面帶裝的是哪個 commit：`kit 0.32.14 (c0bc12d)`。同一個版本號出版後還會再收改動（今天 0.32.14 之後又 36 個 commit），只看版本號會以為修正沒換上；各台換沒換以 commit 為準（CI 也是比 commit）。從 clone 直接跑、沒有 `.rev` 時照舊只印版本號（卡 #71 行動 21）。
- 新：審查的格在卡上說「58d904d7 給過」（`kit task say`，或傳 hc 訊息被記到卡上的 `--kind hc`），等 `review:58d904d7…` 的行動就醒了，跟送 `kit event review <sha> ok` 一樣（記 `met`、`reviewed`）；說「要改」「退回」「不行」這類就當 `fail`。只看這張卡上還在等的 sha，剛好提到一個才算，提到兩個不同的、沒說給過也沒說要改、那個 sha 已經 reviewed、`notice`／`note` 都不動。以前審查的格只說一句、沒人送事件，等的那格一直掛著「過了預計時間」（卡 #152 行動 30）。
- 新：commit 訊息除了 `Task: N`，可以多寫 `Action: K`（幾個用 `,` 隔開，例如 `Action: 3, 5`）：CI 對那個 commit 全綠（`kit event ci <sha> ok`）時，kit 自動把卡 N 的行動 K 標 done（proof「CI <sha> 全綠（commit 寫 Action: K）」），做完忘了標的斷點少一個。commit-msg 鉤子（`kit task check-commit`）檢查那些行動在卡上、還沒 done，不對就擋下。卡在別台時用 `kit event … --action K,K` 帶過去；`--covers` 的舊 commit 各照自己寫的（卡 #71 行動 16）。
- 新：目標數字自動開卡、結卡。放卡片那台的 `office.conf` 寫 `goals=<機器>:<路徑>`（home 的排程每 10 分鐘寫的 `goals.json`）和每個目標一行 `goal.<鍵>=<上限> <負責格> <名稱>`：`kit office patrol` 最多 5 分鐘讀一次，超過上限就開「目標超標」卡、`kit task goal` 給負責格；回到上限內連續 2 小時，kit 自己標做完。`kit office metrics` 最上面多一段「目標數字」，`--json` 多了 `goals`（kit api 1.59；卡 #79 行動 15）。
- 改：office.conf 的 `hold=` 頭尾和中間多的空白、tab 都認得；`22:00-02:00` 跨午夜、`5-1` 跨週日都算；看不懂的寫法當成在時段裡（不重開、不更新，並說看不懂），以前是當成不在時段、照樣重開。`kit status --json` 的 `hold` 是整理過空白的那串。時間照那台電腦的時鐘（t1h 審 bc6baf5，卡 #151 行動 14）。
- 修：umask 0002 的機器（home）上，`claude plugin install／update` 建的外掛快取（`~/.claude/plugins/cache/kit/<外掛>`，hook 從這裡跑）是群組可寫，「只跑自己的檔」的 hook 檢查不過就整個不跑、沒有訊息。kit 裝完、更新完外掛後把那份也拿掉群組和其他人的寫入（kit 自己那份本來就有；Codex 的那份一樣）（t1h 審 f7c9409，卡 #152 行動 5）。
- 修：待答題集中到放卡片那台之後，別台的 agent 轉送過去的 `kit pending answer`／`undo` 帶 `--from desktop`／`phone` 也會被當成站長在 App 答的。現在放卡片那台收到別台轉送來的（`KIT_TASKS_HERE`），一律記成 `terminal`，誰答的照那台的格記；desktop、phone 只認這台自己的 App，auto 只認 kit 自己照 `--default` 答的（t10v 審 62976cc，卡 #152 行動 25）。
- 修：Windows 的 Claude Code 跑指令用的 Git Bash 找不到 `kit`（它只認 `.exe`，不認 `kit.cmd`），交易格以為那台沒裝 kit，規則和鉤子要的 `kit note`、`kit task` 都只能請別格代貼。`install.ps1` 在 `kit.cmd` 旁邊多放一支 `kit`（sh 寫的，轉給 `lib\kit.ps1`）；裝好、`kit self-update` 之後在 Git Bash 直接打 `kit` 就行（卡 #152 行動 3）。
- 新：`kit event ci <新 sha> ok|fail --covers <舊 sha>,<舊 sha>`：CI 排隊時較舊的 commit 併進最新的一輪測，等 `ci:<舊 sha>` 的行動以前永遠等不到；現在照這輪的結果一起叫醒（卡 #152 行動 23）。CI 每輪結束時用 `--covers` 列出這輪包含的舊 sha。
- 新：等背景的子 agent。`kit sync` 在 Claude 加 `SubagentStop` 鉤子（`kit subagent-hook`）：子 agent 做完就送 `kit event on subagent-<agentId> done`，所以 `kit task act N K --wait on:subagent-<agentId>` 會被叫醒（`agentId` 是 Agent 工具回的那個，轉成小寫）。沒有人等就什麼都不記（卡 #152 行動 18）。
- 修：送訊息的鉤子（`kit task sendcheck`）以前只要指令裡有空白接 `hc send` 就當成在送，引號裡的說明文字也算，例如 `kit task act 3 2 done --proof "…（hc send 回 queued）"` 被擋下要卡號。現在只看指令開頭的位置（整段開頭、換行、`;` `&&` `||` `|` `(` `$(` 反引號之後，`then` `do` `else` `{` 之後，可以先接 `sudo` `env` `command` `exec` 和 `X=值`）；引號裡、heredoc 的內文、註解都不算。`xargs`、`bash -c '…'` 裡的看不到，只是少一次標卡提醒（卡 #152 行動 27）。
- 新：hc send 的訊息開頭寫 `[無卡]`：明說跟卡無關，鉤子放行、不補卡的標籤；只寫 `[#頻道]` 也照舊不補卡號（卡 #152 行動 19）。
- 改：`kit tab resume` 沒記到那一格的 Claude 對話時，改讀 `hc get <分頁> --json` 的 `argv`（前景程式的，再來是那一格開起來時的）裡的 `--resume <對話>`（卡 #152 行動 20）。
- 新：`office.conf` 的 `hold=08:30-13:40`（可加星期 `1-5`，沒寫就是平日）：時段裡 kit 不列要重開的 agent（`kit status --json` 的 `relaunch` 是空的、`hold` 是那個時段）、`kit self-update` 不更新（錯誤代碼 `held`，`KIT_HOLD_OK=1` 才更新）。給下單機盤中用：kit 一更新 Kit 面板就重開 agent，交易代理在盤中被重開三次（卡 #151）。不支援跨午夜的時段。
- 修：外掛沒寫版本號時（例如 unslop、舊的 nvim-jay），Claude Code 記的版本一直是 `unknown`，kit 重裝它只說「已經裝了」、不更新記錄（較舊的 Claude 讀快取，會一直用 11/18 那份）。現在 kit 的外掛清單給 Claude 的每一項寫上 kit 算的內容雜湊當版本（外掛自己的 plugin.json 有寫版本時以它為準），裝完再跑一次 `claude plugin update`，換了內容就記成新的版本（卡 #152）。
- 新：hc 訊息自動記到卡上。格子收到開頭是 `[#頻道 #N]` 的 hc 訊息時（Claude、Codex 的 UserPromptSubmit hook），kit 把它記成卡 #N 的一行 `hc`（誰送的 → 哪一格收到、原文），只記不送。卡的討論串就是大家講話的先後，兩格互傳定案交叉了，看卡就知道哪一則在後（卡 #152，t5：定案只在 hc 訊息裡、交叉了不知道哪則算數）。`kit task show` 印成「t7 → t8（hc）：…」，`--json` 的 `thread` 裡是 `"kind": "hc"`、`"extra"` 是送的人。`kit task say N --kind hc --to <送的人>` 是它用的寫法。
- 修：卡片放在別台（`office.conf` 有 `tasks=`）時，`kit note --task N "…"` 在本機找卡，說「沒有任務 #N」；沒給 `--task` 時，這格接的卡也收不到這行進度。現在進度照樣記在這台，卡上那行轉到放卡片那台記（`kit task say N --kind note`：只記在卡上、不送給任何人）。
- 修：用 `sudo claude` 跑的格，sudo 把 `HC_TERMINAL_ID` 拿掉了，kit 找不到自己在哪一格：卡上記成「<機器>/<使用者名>」，派給那格的行動它標不掉（「別台的格只能標派給自己的行動」，#152 行動 22），也收不到通知、說明頁不更新。現在沒有 `KIT_TAB`／`HC_TERMINAL_ID` 時，kit 往上找最近一個在終端機上、有這兩個變數的程序（那格自己的 shell），一次 kit 只找一次；遠端 `hc exec` 轉來的（`KIT_TASKS_HERE`）和沒有終端機的程序（hc 的常駐程式）不算。Claude 的狀態 hook 也照這樣找。`KIT_TAB_PARENTS=0` 關掉（測試用）。Windows 沒有 sudo 拿掉環境變數的問題，不用改。
- 修：派給 `<這台>/<格>`（例如在 m1 上寫 `--agent m1/t3`）時，這台的 hc 不認得自己的名字，巡邏一直報「叫不到」，自己的 stopcheck 也看不到這項。現在 `--agent`、`--to`、`--with`、`--owner`、`--wait ask:` 寫的 `<這台>/<格>` 一律存成 `<格>`；舊卡上已經這樣寫的，叫醒和巡邏也當成這台的格。
- 修：巡邏把「已經做完的卡」在頻道上的開工貼文（`[#頻道 #N] 開工：…`）也列成沒人回的卡住，清單裡 8 則都是收掉的卡，主管會被叫去回。現在卡做完了，它的頻道貼文就不算。
- 修：kit 複製 skill 和外掛（Claude、Codex、omp 的那份）之後，收掉群組和其他人的寫入權限。umask 002 的主機裝好的檔是 660，nvim-jay 的 hook 只跑「只有你能改」的檔，所以在那台永遠不跑；root 跑的 hook 也不該讓別人能改。
- 新：一件事一張卡（卡 #90 會議 #4，站長問「你們解決問題有開任務嗎」）。`kit task act` 加行動時，那張卡沒做完的行動超過 8 個（`TASK_ACTMANY`）就提醒「跟這張卡不同的事，請 kit task new 另開一張」。站長自己打的字（不是 `<hc from>` 的訊息、通知或 / 指令），Claude 和 Codex 的 UserPromptSubmit hook 提醒一句：新的問題先開卡；同一格一小時最多一次。
- 新：`kit office say` 同一句話再說一次（Kit 面板的「接回失敗」每分鐘一句就是這樣），那張卡還開著或 30 分鐘內才收的，就記在那張卡上，不開新卡、不開分工會、不再叫主管；JSON 多 `"again": true`。有 `--tab` 時要同一格說的才算（卡 #94，主管：#98 重複了 #94）。
- 新：會議收了（`kit task meet --close`、`act --agent` 派好分工、分工會十分鐘沒人回），還排在成員那格、沒送進去的會議問題一起撤回（`hc unqueue`），不會收了會還叫各格回一次（t1cy，卡 #140：十張卡的分工會已結論，還是叫 6 格各回一次）。
- 改：接卡（`kit task take`、`task new --channel`）不再馬上開分工會、叫頻道每一格回。先記下「要開分工會」，接卡那格這一輪停下來（stopcheck、Stop hook）或十分鐘後巡邏時還沒派人，才開會；已經用 `act --agent` 派好的，不開會，頻道只說「開工：標題。分工：做什麼（誰）」（t1cy，卡 #140／#150：接卡下一秒就派好，別格還是被叫去回「不歸我」）。
- 新：`--wait deploy:<PR 號碼>`：只在 `kit event pr <號碼> deployed`（上線了）時叫醒，CI 綠、合併都不算；上線後才做的事（驗正式站、通知）不用靠記得（qt-app，卡 #50、#134）。
- 修：還沒人接的卡，agent 用 `kit task say` 說的話以前送不到任何人；現在送給開卡的那格，開卡的就是自己或沒有，就送主管（t18，卡 #105、#152）。
- 改：`kit task done` 時卡上還有任何沒做完的行動（自己的、沒在等事件的也算），就擋下來，列出是哪個、誰的、等什麼：卡關了它們就叫不醒、也不會再列（qt-app，卡 #87、#152）。真的整張不做了加 `--all`：照樣關，沒做完的行動跟著關掉並印出來。
- 新：`kit task act N "…"` 這張卡已經有一樣的行動還沒做完（去掉空白和標點後文字一樣），提醒「行動 #k 已經有了（誰的）」，照樣記下（卡 #152：兩格各開了一樣的行動）。
- 修：`kit task act N K 字…`（K 是已經有的行動，後面不是 done／--wait／--agent）以前會把「K 字…」開成新行動，現在是 `usage`，說正確用法（卡 #152）。
- 改：`kit task say N`（`reply`，沒給 `--to`）也送給最近在這張卡上說話的那一格（最後一行不是自己寫的 reply／fyi），不只接這張的格子：回問題時問的人收得到（卡 #152）。
- 新：`kit pending add --id` 用 `real-`、`key-`、`secret-`、`dbw-`、`del-`、`money-`、`sec-` 開頭的題（真錢、金鑰、正式資料庫寫入、刪資料、花錢、放寬資安），沒有 `--sign` 就擋下：只有站長本人的指紋簽章算數（home/t2，卡 #95：`--from desktop` 是自報，同一個帳號的 agent 改得掉）。
- 修：`kit pending add --task N` 的題目被答了，除了出題的格，那張卡的接手格和還有沒做完行動的格也會收到「站長答了 <題名>：「答案」（在 desktop／phone／terminal 答的；題目：…）」（home/t2，卡 #95：別台掛的題答了，卡的負責格不知道，#5615 一直等）。
- 修：`office.conf` 有 `tasks=` 的機器，`kit pending`（`add`、`answer`、`done`、`undo`、`sign-message`、列表和 `--json`）改成跟 `kit task` 一樣到放卡片那台跑：題目和 `decisions.log` 只有一份，`--task N` 找得到卡，在那台答了別台也不再列，回答用 hc 送回 `<機器>/<格子>`；出題的程式那台看不到，留到答了或 `done`（卡 #152：home 上 `pending add --task 89` 說沒有 #89、同一題兩台各一份、別台讀不到答案）。也修了 macOS 內建的 bash 3.2 讀不了 kit（`pend_tell_card` 的 `case` 寫法；`hc exec` 沒有登入 shell 時就是用它）。
- 修：`kit task act … --wait ask:<格或 agent>` 設下去時，kit 用 hc 告訴那一格「<誰> 在等你回（行動 #K）：<行動>（回：`kit task say N --kind reply "…"`）」，卡上記一行通知；等的是這台的 pending 題、或沒有格對得上的名字就不送（卡 #90：home/t1d 等 `ask:t16q` 九小時，t16q 一直不知道有人在等它）。
- 修：`kit task act … --wait ci:<sha>`／`review:<sha>` 設下去時，那個事件已經有結果（綠／紅、給過／退回）就直接記成到了，回「已經綠了（HH:MM），不用等，現在就做」；以前等待設在事件之後就永遠不會醒，巡查一直報過了預計時間（卡 #152 行動 #29 等 `ci:ec3d63c`，設的時候已經綠了一小時）。
- 新：commit-msg 鉤子遇到 `KIT_CI=1` 照樣放行，但每次都記一行到 `~/.config/agentkit/kit-ci.log`（時間、格、使用者@主機、repo、commit 標題），誰繞過檢查看得到（t1h 審 385：`KIT_CI=1` 誰都能設；卡 #71）。
- 修：`kit sync` 每次都把 Claude 的 kit 外掛快取（`~/.claude/plugins/cache/kit`）改成別人不能寫；以前只有重裝外掛時才改，6e6606f 之前就裝好、內容沒變的快取一直是 775／664，hook 不會跑（home/t1h 驗卡 #152 行動 #29 時發現）。
- 修：巡邏找「同一件事做了 3 次」時，不算程式經 hc 送到卡上的訊息（送的人沒有 agent、也不是格，例如探針的 `home/jay`）：那本身就是機制，以前會被當成有人手動重做，自動加「做成機制」行動（卡 #90 行動 30，t1d6 在 #171 提）。
- 新：事件種類 `scratch`：試跑區（`app-ci --scratch`）送 `kit event scratch <sha> ok|fail|queued|running`，只叫醒 `--wait scratch:<sha>`；`--wait ci:<sha>` 只等正式那輪（以前同一個 sha 試跑綠就把等正式 CI 的行動叫醒，t1d6 卡 #137、#42、#160、#168，卡 #152 行動 33）。app-ci 改送 `scratch` 之前，試跑照舊送 `ci`。
- 改：`--wait ask:<格或 agent>` 要那一格 `kit task say N --kind reply --answers K "…"` 才算回了行動 K；沒加 `--answers` 的回覆記成進度（等待旁邊看得到），不再叫醒等的人。以前對方每回一句進度（「合併了、等部署，上線我叫你」「還在等 t1h 核數字」）都把等「上線了」的行動叫醒，t1d6 一天重掛等待約 10 次（卡 #160、#158，卡 #152 行動 32）。kit 通知被等的那一格時會寫怎麼回。

## 0.32.13（2026-12-08）

更新後要做：每台 `kit self-update`；已經開著的 Claude 下一次提問或停下時就生效。

- 修：Herdr 把還在跑的 Claude 畫成 zsh（卡 #86）。原因在 Claude 本身：啟動時問終端支不支援狀態回報（OSC 7501），只等 2 秒；接回大對話（約 30MB 以上）時它忙著讀對話，終端的回覆來不及被讀到，就當成不支援，整段都不送狀態。現在 kit 的 Claude hook 自己補送：啟動或接回時 `idle`、送出提問時 `working`、停下時 `idle`（被 kit 擋下繼續做時 `working`）。只在 Herdr 裡（有 `HC_TERMINAL_ID`）的 Claude 送；Claude 自己也送時重複無妨。Windows 的 hook 跑在隱藏的 console、寫不到那格，改呼叫 `hc report`（herdr-core 1626018 起；舊的 hc 沒有這個指令就什麼都不做）。

## 0.32.12（2026-12-08）

更新後要做：每台 `kit self-update`。kit api 1.58。

- 新：任務卡看得到狀態。`kit task show/list --json` 每個行動多了 `now`（在做、在等什麼、還沒動、做完了；誰、從什麼時候、下次叫醒、最後說的一句），卡多了 `stuck` 一句「現在卡在哪」。電腦和手機都讀這兩個欄位（卡 #93，站長 12/8：「看卡不知道卡在哪」）。在卡上說話（含別台經轉接說的）、設 `--wait` 都算在做。
- 新：`kit office patrol` 多抓一種卡住：行動派出去 30 分鐘還沒動（`now.state` 是 `idle`、沒有 `--after`），記成 `act`「行動 #k 派了還沒動」，`--nudge` 時叫醒那個行動的負責格（30 分鐘內提醒過就不再叫）。在等事件、等時間的不算（卡 #93 會議）。
- 改：CI 綠叫醒等它的行動時，訊息最後附上標做完的那一句（`kit task act N K done --proof "ci <sha> 綠：<看到什麼>"`），綠了不再忘記標（卡 #93 會議）。

## 0.32.11（2026-12-08）

更新後要做：每台 `kit self-update`。kit api 1.57。

- 新：`kit pending add … --choice 通過 --choice 要改 --default 通過 [--after 24h]`：時間到還沒人按，kit 自己照預設答（決定紀錄記成 `auto`），照常告訴掛題的格（「[沒人按，時間到照預設]」）、在卡上記一句、叫醒 `--wait ask:<題名>` 的行動。`--after` 預設 24 小時，最多 30 天；`--default` 要是其中一個 `--choice`；`--sign` 的題目不能有預設。`kit office patrol` 和每次 Claude 停下來（`kit task stopcheck --hook`）都會看一次。`kit status --json` 的 pending 多了 `default`、`auto_at`。站長 12/8：「驗收題掛 24 小時沒人按就算通過」（t56k，卡 #71）。

## 0.32.10（2026-12-08）

更新後要做：每台 `kit self-update`。

- 改：`kit task act … --wait ask:t1d` 這種只寫格號的，這台的 hc 找不到那一格就擋下，提示「是不是 home/t1d？」（跟 `--agent` 一樣）。以前收下了卻永遠叫不醒（t1d6，卡 #90）。kit pending 的名字（`ask:t1d-26`）、`ask:機器/格` 照收。
- 改：`--wait ask:<鍵>` 的鍵不是這台的 pending 題、也不是格或 agent，印「kit: 提醒：…沒人跑 kit event ask <鍵> 就不會醒…」，照樣記下（t1d6，卡 #90）。等站長答題用 `kit pending add --id <鍵>` 掛，答了 kit 自己送 `kit event ask <鍵> answered`。

## 0.32.9（2026-12-08）

更新後要做：每台 `kit self-update`。`--proof` 只寫一句話現在會印「提醒」，之後會擋：腳本或提示裡的例子要附證據。

- 改：標做完的 `--proof` 要附查得到的證據：commit（`repo@sha` 也行）、`#號碼`（`owner/repo#PR` 也行）、網址、`機器:/路徑`、`C:/路徑`、或這台的檔案（截圖、CI 日誌，要真的在）。寫到的 commit 這台的 CI 記錄是紅的或還在跑也算不夠（寫了好幾個，有一個綠就算）。先只印「kit: 提醒（之後會擋下）：…」，還是記成做完（t6f、t18：先警告一天）。站長：「說好了沒驗」「沒確定對不對就上了」（卡 #79）。

## 0.32.8（2026-12-07）

更新後要做：每台 `kit self-update`。標做完要 `--proof`：腳本或提示裡寫 `kit task act N K done`、`kit task done N` 的要加上。

- 改：`--wait ask:` 也收別台的格（`ask:home/t2` 這種 `<機器>/<格>`），那格在卡上 `--kind reply` 就算回了（t10v 回報）。
- 改：別台的格（例如 win-build 經轉接跑 kit task）標做完，只能標派給自己的行動（t1h 建議）。
- 新：`kit pending add … --say "<你要打的那一句>" [--in <格子>]`：被權限擋住、要你親口說一句的事，一開始就把你要打的字寫出來；`kit pending` 多一行「到 <格子> 打：<那一句>」，JSON 每一筆多 `say`、`in`（沒有是 `null`）。`--blocking`：卡住上線；`kit pending` 先列「【卡住上線】」，其他的在「【不急】」，各自新的在前；JSON 多 `blocking`。
- 新：巡邏抓「同一件事做了 3 次」：還沒做完的卡上，行動或人說的話（拿掉 sha、數字、空白、標點後一樣）出現 3 次以上，就給接的人加一個行動「做成機制：…」、記一行 `notice`，一件事只加一次；`kit office patrol --json` 多 `repeats`。
- kit api 1.55（`kit pending add --say --in --blocking`、`patrol` 的 `repeats`）。
- 新：標做完要附驗證。`kit task act N K done` 和 `kit task done N` 一定要 `--proof "跑了什麼、看到什麼"`，沒給就擋下（`usage`），什麼都不寫。驗證記在那一行，`kit task show` 看得到（「做完了，驗證過：…」），`--json` 每個行動有 `proof`。不再有「說修好了卻沒驗」的做完。
- 新：目標卡。`kit task goal N --owner <誰> --due <HH:MM 或 "YYYY-MM-DD HH:MM"> --when "完成條件"`：一件事有一個人負責到完成。卡還沒做完，負責的那格停下來時會被擋（「目標卡 #N 還沒達成：…（期限 …）」），除非它有行動用 `--wait` 在等；過了期限還沒做完，`kit office patrol` 列 `goal_overdue`，`--nudge` 問主管。
- kit api 1.56（`--proof`、`kit task goal`、`goal_card`、`goal_overdue`）。更新後：腳本或提示裡寫 `kit task act N K done`、`kit task done N "…"` 的，要加 `--proof "…"`；卡在別台（`tasks=`）時，放卡片那台也要先更新。

## 0.32.7（2026-12-07）

更新後要做：每台 `kit self-update`。接回對話要那一格的 Claude 在新版 kit 下開過一次（之前開的沒記到對話）。

- 新：`kit tab resume <分頁> [--json]`：那一格的 Claude 結束了、只剩 shell，主管不用叫你去按：kit 在那一格打 `kit open claude --tab-env HC_TERMINAL_ID -- --resume <它上次的對話>`（`hc send --force`）。對話是 Claude 開起來時 kit 的鉤子記在那一格 `tab.tsv` 的 `session`（只記那一格自己的 Claude，它裡面跑的 `claude -p` 不算）。沒記到、不是 Claude：`no_session`，說要自己打什麼；agent 還在跑：`live`；Herdr 沒有那一格：`not_found`；別台的格子：`usage`，告訴你用 `hc exec --on <機器>` 到那台跑。
- kit api 1.54（`kit tab resume`）。
- 新：改派。`kit task act <編號> <行動編號> --agent <誰>`：還沒做完的行動改給另一個人（卡上多一行 `give`），叫醒新的人，原本的人排隊中的叫醒拿掉、之後也不再算他的（stopcheck、巡邏、叫醒都看最新的那個）。行動不存在：`not_found`；已經做完：`exists`。

- 新：把別格寫的行動標成做完（`act N K done`），而它 5 分鐘內才動過這張卡時：這裡提醒一句，也馬上用 hc 告訴它（兩格同時去重、互相標掉對方的行動，能馬上發現）。
- 改：停下來時「這一輪 commit 了 N 個、卻沒有卡」不再算訊息裡有 `Task: N` 的 commit（已經對到卡），共用同一份程式碼時別格的 commit 不會算到你頭上（t1cy 問卷）。
- 改：`kit note --page` 產生的說明頁，「等你」新的排前面；進度那行的 project 寫這格手上卡的頻道或卡號，不再是資料夾名（主管建議）。
- 說明：`ask:<格>` 是「等它回一句」，回什麼都算；等放行、等做完用 `on:<名字>`（README「等事件」）。
- 改：巡邏的 `unreachable` 只算 hc 明確說「沒有這一格／這台」的；那台機器暫時連不上、逾時，不算叫不醒（主管審 0.32.6：home 連線不穩時會誤報一大批）。
- 改：事件開的卡（例如沒人在等的 CI 紅）接下時不開分工會議，不再把頻道裡每一格叫來各回一句「不關我」；要叫誰由主管決定。
## 0.32.6（2026-12-07）

更新後要做：每台 `kit self-update`。

- 新：`kit office patrol` 多兩種卡住：`unreachable`（行動 `--agent` 給的名字，kit 沒綁格子、hc 也找不到）、`no_agent`（那一格只剩 shell，agent 沒在跑）。`--nudge` 時交給主管（`巡邏：行動 #K 派給的 X 叫不醒…`），每段時間一次。
- 改：`--nudge` 原本要問「行動是誰的」，那個人叫不醒時改問主管，不再送到沒人接的地方。
- 新：被問的那一格在卡上 `kit task say --kind reply`，這張卡上等 `ask:<它的 agent 或格子>` 的行動就算回了（結果 `answered`，說明是它回的話），叫醒等的人。

- 修：`--wait … --eta` 記的時間和預計時間用同一次讀的時鐘（主機很忙時兩個差一秒，測試偶爾紅）。
- 新：`kit event ci <sha> ok|fail --pr <號碼>`：PR 的 CI 跑完時，等 `pr:<號碼>` 的人也會被叫醒（等待不結束，合併才算到），不會再另開「沒人在等」的卡。
- 修：從別台寫卡（`kit task` 轉到放卡的那台）卻沒有格子身分時（例如 root 的 shell、腳本），卡上記成「那台/使用者」，不再顯示成「你」、也不會被當成站長問的話。
## 0.32.5（2026-12-07）

更新後要做：每台 `kit self-update`。

- 修：一張卡開過分工會議（就算已經收了），再 `kit task take` 不會再開第二次。
- 新：`kit event pr <號碼> blocked|stale --note "…"`：PR 全綠卻被標籤、WIP、draft 擋著，或太久沒動，叫醒等 `pr:<號碼>` 的人、寫明原因，但等待不結束（記成進度）；之後 `merged` 才算到了。送的是看 PR 狀態的程式。

## 0.32.4（2026-12-07）

更新後要做：每台 `kit self-update`；Kit 面板（自動壓縮）和手機版跟著新版讀 `compact`。

- 新：`kit compact <位址> queued|sent|done|clear`：Kit 面板的自動壓縮做到哪記在 kit（`~/.config/agentkit/compact.tsv`），`kit status --json --fields compact` 印 `compact: [{address, state, at}]`，30 分鐘後不列。桌面和手機都讀這裡，不再各看各的。
- 接卡的人 `kit task act … --agent` 分出行動時，順手結束它開著的分工會議。
- 卡上的行動已經寫了誰做（`--agent`），接卡不再開分工會議；分給別格的行動不留在別人的 `kit task stopcheck`。
- `kit office metrics`：連得到但那天沒資料的機器寫「沒有資料」，不再寫「沒量到」。
- kit api 1.53（`kit compact`、`kit status --json` 的 `compact`）。

## 0.32.3（2026-12-07）

更新後要做：放卡片那台的 `office.conf` 加 `improve_task=<改善規矩的卡>`（要的話再加 `improve_agent=<誰做>`），每台 `kit self-update` 再 `kit sync`（別台要新版，`kit office metrics --raw` 才量得到）。

- 新：`kit office metrics [--days N] [--json]`：辦公室有沒有照卡的規矩做，一天一個數字：commit 有寫 `Task:`、hc 送話自己標了卡、接卡後有講分工、開著的卡沒卡住、說在等的行動有 `--wait`、CI 紅後卡上有人講話。印昨天的百分比、目標、沒做到的是哪幾格、每台各自的、近幾天的走勢。
- 新：放卡片那台每天第一次跑 `kit office report`、`patrol` 或 `metrics` 時量一次昨天的，存進 `~/.config/agentkit/office-metrics.tsv`（一個指標一行）；別台的 commit 和送話用 `hc exec --on <那台> -- kit office metrics --raw` 拿，連不到記「沒量到」，不算 0。不加排程。
- 新：連 2 天沒到目標：在 `office.conf` 的 `improve_task=` 那張卡加一個行動「<指標> 只有 N%（目標 90%），主要是 <哪幾格>：補機制」（給 `improve_agent=`），同一個指標還開著就不再加。連 3 天到目標：卡上記一行「達標」。沒寫 `improve_task=`：只顯示，不加行動。
- 新：目標預設 90%，來源的 `kit.yaml` 可以改：`targets:` 底下 `send: 80` 這樣（1–100）。
- 新：`kit office report` 多一行「昨天的指標沒到目標：…」或「昨天的指標都到目標了」（`--json` 的 `metrics`，沒量過是 `null`）。
- 新：`kit task sendcheck`（hc 送話前的鉤子）把這一格送的每則記成 `own`（自己標了）、`auto`（kit 幫忙補的）、`deny`（擋下的），在 `~/.config/agentkit/office-sends.tsv`，最多留最近 4000–5000 則。
- kit api 1.52（`kit office metrics`、`kit office report --json` 的 `metrics`）。

## 0.32.2（2026-12-07）

- 任務卡上講的話（`kit task say`、`act`、`meet`、`done` 的說明、頻道的 `say`／`reply`、goal/why/bounds/verify）上限從 300 bytes（約 100 個中文字）放寬到 1500 bytes（約 500 字）；卡的標題還是 300。之前 agent 回站長的話被截掉一半。

更新後要做：團隊來源的 `kit.yaml` 加 `compact: 60`，每台 `kit self-update` 再 `kit sync`；已經開著的 agent 重開才讀得到。

- 新：`kit.yaml` 的 `compact: N`（1–99）：`kit sync` 讓 Claude（`env.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE`）、Codex（`model_post_turn_compact_threshold_percent`，一輪回完時）、omp（`compaction.thresholdPercent`）在 context 用到 N% 時自動壓縮。你自己設的別的值不動（提醒一次）；拿掉 `compact` 或 `kit uninstall` 只收回 kit 寫的。
- 新：`live <sha> --from <PR head>`：squash 合時用審過的 PR head 比。
- 新：`--file <路徑>`：裝的是檔案（主機腳本），記 sha256 前 8 碼，`kind` 是 `file`；檔案跟檔案比 hash，種類不同是 `null`。
- 新：`live --read <repo|檔案> [--on 機器]`：kit 自己讀（`how` 是 `read`），直接給的是 `reported`；外面的 `same` 只算 kit 讀到的。`kit self-update` 換版後自動記到卡上還沒做，先由出版的程式跑 `--read`。
- 改：排隊的訊息同一件事一個 key，新的取代舊的（叫醒 `task:N:act:J`、事件 `task:N:event:種類:鍵`、巡邏 `task:N:patrol`、頻道 `chan:頻道:編號`），不再每則一個 key 一直排著重放；同一個事件叫醒同一格的幾個行動合成一則；每則前面帶送出時間 `HH:MM`；hc 有 `--ttl` 時巡邏帶 idle、叫醒帶 6 小時；行動或卡 done 時 hc 有 `unqueue` 就丟掉那張卡還在排的。
- kit api 1.51（1.47：shas 那些；1.48：`--fields`、`kit list` 快取；1.49：check-commit、`relaunch`；1.50：`kit task mine`、`sendcheck`、Stop hook 看 commit；1.51：分工會議、stopcheck 的 `split`／`splitq`、`kit office report` 的 `split`）。
- 快：`kit status --json` 在 Mac 負載 165–190 時從 5.3 秒變 1.2–1.6 秒（每一項等你的事不再一行一個 `sed`／`grep`，每張卡的 ask 一個 awk 讀完，JSON 在 shell 裡組、不開子行程；格子綁的 agent 一個 awk 找）。讀的時候本來就不跑 git（sha 的 tree 在 `kit task set` 時就存了）。kit.ps1 這次沒變快（它的時間大多在讀任務卡和 PowerShell 本身啟動）。
- 新：`kit status --json --fields tasks,channels,pending`：只要的區塊，其他不算（同上的負載下 0.8 秒）。可以挑 `self`、`approvals`、`pending`、`tasks`、`office`、`channels`、`sources`、`answered`；不認得的：`usage`。`kit`、`api`、`user`、`at` 一定有。
- 改：`kit task act <編號> <K>` 只有一個數字、沒有別的：不再開一個內容是那個數字的行動，報錯（`usage`）。K 是已經有的行動：告訴你標做完用 `kit task act <編號> <K> done`、要等什麼用 `--wait`。
- 快：`kit list --json` 有快取（`$KIT_CONF/cache/list-*.json`，key 是 `--dir`、`--pid`、`--tool`、PATH 和 HOME）：kit 的狀態、machine.yaml、blocked、unsent 的內容，來源裡的檔（`.git` 只看 HEAD、refs），kit 自己，那個資料夾和上面幾層給 agent 讀的檔（CLAUDE.md、AGENTS.md、.claude、.agents、.omp、.codex、.mcp.json），這個帳號的 skills 都沒改，就直接回上次的；改了才重算。最多一小時。同一個請求（同一個 key）有另一個 kit 正在算：等它算完、直接拿它的（每個 key 一個鎖，它的 kit 不在了或等了 5 分鐘就拿走）；所以面板同時叫十幾次，只算一次。--pid 也在 key 裡（每格的 agent 不同，loaded、here 不一樣），每格第一次還是要算一次。Mac 負載 80–130 時：重算 17–25 秒（跟以前一樣），沒改 0.6–1.3 秒。沒看的：`~/.claude.json`（一直在寫）、工具自己資料夾裡裝了什麼（kit sync 會改狀態，一樣會重算）。
- 新：`kit list --json --fields`：`summary`（算好的摘要：`{"user", "agent", "used": {"rule", "skill", "mcp"}, "new": {…}}`，used 是 status `used` 或 `required` 的數量）、頂層區塊（`sources`、`tools`、`claude_mcp`、`items`、`blocked`、`kit_version_wanted`、`sign`、`here`）、`items.<欄位>`（每項只給這幾個欄位）。`kit` 一定有。不認得的：`usage`。
- 修：`kit list --json` 的快取也看 PATH 上每個資料夾（程式裝上、拿掉）、`~/.npmrc`、kit 的 deps、plugins、tools；沒改、從快取回的時候，還沒送出的來源一樣照時間提醒（unsent）。
- 新：commit 要對到任務卡。`kit task check-commit <訊息檔>`：要有 `Task: N`、卡在而且沒 done（卡在別台就去問那台）；沒有就擋下，說先 `kit task new "…" --channel <頻道>` 或用已有的卡、加 `Task: N`。Merge、Revert、fixup、`KIT_CI=1` 放行；問不到卡先放行。`kit sync` 把它裝成每個頻道 repo 的 commit-msg 鉤子（原本的改名 `commit-msg.pre-kit`、先跑；`core.hooksPath` 有設就裝那裡；在 git 裡的鉤子不動，說一聲）。
- 新：`kit office report` 多一行昨天各頻道 repo 有 `Task:` 的 commit／全部（`--json` 的 `commits`）。
- 改：要重開才讀得到的 agent，預設不問你了（`office.conf` 的 `relaunch=auto`，沒寫就是）：記在 `kit status --json` 的 `relaunch`（`[{"address", "tool", "what"}]`），Kit 面板照它自己重開；`kit sync` 撤掉還掛著的 relaunch 那題。要照舊問：`relaunch=ask`。`kit status --json --fields` 多了 `relaunch`。
- 新：Stop hook 也擋「這一輪 commit 了，這格卻沒接著還沒做完的卡」（一輪擋一次；`stop_hook_active` 時不擋）。
- 新：`hc send` 交代別格要標卡。Claude 的 PreToolUse 鉤子（`kit task sendcheck --hook`）：手上一張卡自動補 `[#頻道 #N]`；好幾張、沒有卡就擋下說怎麼做；`[#頻道]` 放行。Codex（`kit codex-guard`）、omp（kit 的鉤子模組）改不了指令，擋下並說要補什麼。`kit task mine` 列這一格手上的卡。
- 新：開工先講分工。在 Herdr 的格子裡 `kit task take N`（或 `kit task new … --channel 頻道`，沒給 `--to`、`--from-msg`），卡的頻道還有別的成員：自動開會議「分工」問他們（最多 6 個），頻道裡留一句「[#頻道 #N] 開工：標題。請回自己接哪塊：kit task act N "…" --agent <你>，或 kit task say N --kind reply 回意見」。已經有開著的分工會議不再開；頻道只有自己、沒有頻道：不開。
- 新：分工會議開著時，接卡那格的 stopcheck 擋「先在 #頻道 講好分工：kit task meet N --close "誰做什麼"」（`--json` 的 `left` 是 `{"id", "kind": "split", "m", "channel"}`）；被問的成員還沒回（`kit task say N --kind reply` 或自己 `kit task act N … `）列「#頻道 #N 在問分工，回一句」（`kind` 是 `splitq`）。結論（`--close`）也回到頻道那句底下。十分鐘沒人回：下一次 stopcheck 或巡邏自動收「沒人回，照原計畫」，頻道也記一筆、告訴接卡的格。
- 新：`kit office report` 多一行「昨天開工的卡有講分工：有人回的／全部」（`--json` 的 `split`：`{"talked", "all"}`，昨天沒有分工會議是 `null`）。
- 改：`kit task act … --agent`、`new`／`say` 的 `--to` 只寫格子編號（像 `t2`）時，要這台叫得到（有這一格，或 `hc get` 得到）才收；叫不到就擋下（`usage`），連得上的別台有同名的格就提示「是不是 home/t2？」。agent、角色名稱、`機器/格子`、沒有 hc 照舊。
- 修：用非登入的 ssh 跑 kit（CI 的 `kit self-update`、`kit sync`）時 PATH 沒有 `~/.local/bin`，找不到 hc：頻道 repo 的清單寫不出來，commit-msg 鉤子一個都沒裝。kit 自己把 `~/.local/bin` 補進 PATH。
- 修：行動標 done（或整張卡 done）之後，等的事（`--wait ci:<sha>` 等）才到，hc 還是寄給那格。現在標 done 時一起撤掉 hc 裡還在排的「等的事到了」（key 照事件送的完整 sha）；同卡還有沒做完的行動在等同一件事時先不撤。
- 修：commit-msg 鉤子那行 sh 不用 `||`（Windows 的 PowerShell 5.1 語法檢查）；測試：`kit sync` 裝鉤子那段搬到 `list-json.sh` 最後（它改了 `kit list` 的結果）、check-commit 的頻道照卡的頻道比。

## 0.32.1（2026-12-07）

更新後要做：放卡片那台先 `kit self-update`。畫面程式：任務卡 `shas.live` 從一個字串改成每台一筆的陣列 `[{machine, sha, tree, same}]`（舊資料是 `machine` 為 `null` 的一筆），`shas` 多 `sent_tree`、`reviewed_tree`；出版的 CI 改成 `kit task set N live <sha> --machine <機器>`。

- 新：`kit task set N live [sha] [--machine 機器]`：每台各記一筆，沒給是這台。
- 改：每個 sha 記它的 tree；`ok`、`same` 比 tree（套 patch 後 commit 不同、tree 一樣算一致），某台不一樣在 `show` 標出那台。
- kit api 1.47。

## 0.32.0（2026-12-07）

更新後要做：每台 `kit self-update`（放卡片那台先換，別台的 `kit note --page` 才讀得到那台的行動）。畫面程式要讀 `fyi`、`undo`、`shas`、會議的 `step`／`members`／`options`／`conclusion`，或用 `kit office report`、`kit office say --tab`，先確認 `kit api` 至少 1.46。出版的程式（CI）裝好之後跑 `kit task set <編號> live <sha>`，卡上才有「實際裝的」。

- 安全：每個回答記下從哪裡答的：`kit pending answer --from desktop|phone|terminal`（沒給看 `KIT_ANSWER_FROM`，再沒有是 `terminal`）、哪台、哪一格，寫進 `decisions.log` 和 `events.tsv`；`kit pending --json`、`kit status --json` 多 `answered`（一天內答過的，誰從哪按的）。Herdr 桌面版、手機 App 回答時要帶 `--from`。
- 新：`kit channel say --for <格子>`：agent 代轉別格的話時記下原說話的格，`show --json` 每則多 `for`（`from` 是 `null` 才是站長本人）；`kit channel list/show --json` 多 `lead_tab`（kit 對出的負責人格子，對不到是 `null`）。
- 新：站長的問題一定有人回，靠事件不靠巡邏：頻道裡你問的記下送到了沒（`delivered`：送給誰、`sent`／`queued` 對方在忙排隊中／`failed`，回了是 `answered`），負責人沒收到就當下改送主管；卡上你的話一格都沒送到也當下改送主管。負責人每一輪結束時 `kit task stopcheck --hook` 列出「站長問的還沒回」擋住它，回了才放。巡邏只當最後保險：你在頻道問的 10 分鐘沒回就追（agent 問的照舊 `--idle`）。
- 新：題目分「要你按」和「看就好」：只是告訴你的，agent 用 `kit pending add --fyi` 記，`kit pending` 寫「看就好」，`kit status --json` 每一筆多 `fyi`。
- 新：按錯了 10 秒內收回：`kit pending undo <名字>`，題目回到等你，`decisions.log` 和任務卡都多一行「收回：…」，用 hc 告訴那個 agent（一定說，不會默默收回）。`kit pending answer --json` 多 `undo`（收回期限，Unix 毫秒）；要簽的題目（錢、金鑰、下單）簽了就不能收回，是 `null`。
- 新：主管早報存在 kit：`kit office report "早報"`（或 `--file`）寫，`kit office report [--json]` 讀最新一份；辦公室右欄改讀它。
- 新：送審的 3 個 sha 綁在任務卡：`kit task set <編號> sent|reviewed|live [sha]`（沒給就讀 git 的 HEAD）；`act --wait review:<sha>` 自動記送審，`kit event review <sha> ok` 自動記審查 OK。卡片 JSON 多 `shas`（`sent`、`reviewed`、`live`、`ok`、`same`），`kit task show` 多一行三個 sha 並排。
- 新：進度只有一份：在 Herdr 的格子裡 `kit note` 順便照 kit 的紀錄寫說明頁的 `status.json`（等你的題目、進度、卡上的行動、做完的），agent 不用再手寫；手寫過的先跑一次 `kit note --page` 換成 kit 的。
- 新：`kit office say --tab <格子>`：格子上方「開成任務」把來源格記進卡片的格子欄（不算接下，狀態還是 `new`）；`--json` 多 `from`。
- 新：完整會議室：`kit task meet <編號> --step 1-4 --option "做法"… --recommend K` 記會議到第幾步、選項、主管建議哪個；卡片的每場會議多 `step`、`members`（每人交了沒、最後回的話＝他的做法）、`options`、`conclusion`。

## 0.31.9（2026-12-07）

更新後要做：每台 `kit self-update`。放卡片那台（主管那台）的 `~/.config/agentkit/office.conf` 加一行 `machine=<別台的 hc 叫這台什麼>`，送給別台格子的開會和問題才會帶 `--on`。畫面程式要讀 `asking`、`answered`、`asked` 先確認 `kit api` 至少 1.45。

- 修：你在任務卡上說的話（Herdr 辦公室的「在任務上說一句…」）以前只記下來，沒人接的卡也沒送給誰，畫面也沒反應。現在一定送出去：給接的人，沒人接就給主管，送的話是「站長問：…（回：kit task say N --kind reply '…'）」；印「送給 X 了，等 X 回」，`--json` 多 `asked`。
- 新：卡片多 `asking`（還沒回的最早那句：什麼時候說的、送給誰），`thread` 裡你說的話多 `answered`；agent 在卡上說一句就算回了（巡邏的不算）。
- 新：巡邏追你的問題：過了 10 分鐘還沒回（不是 2 小時，你在等），`kit office patrol` 列 `why` 是 `user`，`--nudge` 提醒送給的那個人，提醒 2 次都沒動就交給主管。
- 新：`kit task … --on <機器>`：卡在別台、這台沒寫 `tasks=` 也能回卡（例如被開會問到的別台格子）。放卡片那台有 `machine=` 時，送給別台格子的開會、問題，回覆指令會帶 `--on`。這台還是要能 `hc exec` 到放卡片那台（`hc machine add`），也要寫 `machine=`。
- 修：Windows PowerShell 5.1 呼叫 hc 時，話裡有 `"` 會被切斷；kit.ps1 送 hc 前先跳脫。

## 0.31.8（2026-12-07）

更新後要做：每台 `kit self-update`。每個頻道想指定誰負責回：`kit channel set <頻道> --lead <agent>`（沒指定就是第一個成員，沒有成員就是主管）。畫面程式要用新指令、讀 `lead` 先確認 `kit api` 至少 1.44。

- 新：在頻道講話有入口、有人接。`kit channel say <頻道> "一句話"` 記在頻道自己的紀錄，用 hc 送給頻道的負責人（告訴它怎麼回）；`kit channel reply <頻道> <編號> "回答"` 回一則（問的是 agent 就送回它的格子）；`kit channel show <頻道>` 看最近說了什麼、誰負責、哪些還沒回。
- 新：`kit task meet --with` 可以邀別台的格（`機器/格子`，例如 `home/t2`），問題直接送到那格，它用 `kit task say --kind reply` 回就算回了（以前只收這台的 agent 名字，跨機器的設計審查開不了會）。
- 新：`kit channel say --file <路徑>`（可以好幾個）：成員和負責人每人用 `hc put` 收到檔，送出的那句帶上每人收到的路徑；`show --json` 每則多 `files`。
- 新：負責人 `office.conf` 的 `channel.<頻道>.lead=`，`kit channel set <頻道> --lead <agent>`（只給 `--lead` 其他不動）；`kit channel list` 每行多「負責：X」，JSON（和 `kit status --json` 的 `channels`）每項最後多 `lead`。
- 新：沒人回的問題巡邏會追：`kit office patrol` 列出過了 `--idle` 還沒回的（`why` 是 `channel`，`id` 是 `null`，多 `channel`、`msg`、`lead`）；`--nudge` 提醒負責人，提醒 2 次都沒動就交給主管。
- 新：`kit task new "標題" --channel <頻道> --from-msg <編號>`：把頻道裡的問題開成任務，新卡第一行引用那則，頻道裡記「開成任務 #N」。

## 0.31.7（2026-12-07）

更新後要做：每台 `kit self-update`。畫面程式要讀 `why`、`bounds` 先確認 `kit api` 至少 1.43。

- 新：任務卡多兩欄，跟目標、怎麼驗證一樣用 `kit task set <編號> why|bounds <值>` 寫：「為什麼」（為什麼要做）和「邊界」（不做什麼）。`kit task show` 在「目標」後面印「為什麼：」「邊界：」（有寫才印）。
- `kit task show --json`、`kit task new --json` 在 `verify` 後面多了 `why`、`bounds`（沒有是 `null`）。

## 0.31.6（2026-12-07）

更新後要做：每台 `kit self-update`。畫面程式要讀 `opened` 先確認 `kit api` 至少 1.42。

- 新：`kit event` 結果是 `fail`、沒有行動在等、也找不到相關的卡、有 `--channel` 時，不再只在頻道說一句（沒有人負責，巡邏也不追），改在那個頻道開一張卡「CI 紅：<鍵前 7 碼> <說明>」給主管（`office.conf` 的 `boss=`）接下，第一行是說明，派主管一個行動「看誰該修、派下去（CI 紅沒人在等）」，並像 `kit office say` 一樣送一句給主管的格子（送不到只記卡）。同一個種類和鍵之後的事件（再紅、綠了）記在這張，不再開新的；不自動關。其他結果（例如 `pr` 的 `stale`）照舊；沒有 `--channel` 照舊只記檔。
- `kit event --json` 最後多了 `opened`（這次開了新卡）。

## 0.31.5（2026-12-07）

更新後要做：每台 `kit self-update`。畫面程式要讀 `nudged`、`escalated` 先確認 `kit api` 至少 1.41。

- 新：`kit office patrol --nudge` 同一張、同一種已經連著問了 2 次，中間卡上沒有別的一行（巡邏自己寫的不算），第 3 次不再問接的格子，改交給主管（`office.conf` 的 `boss=`）：`kit task say --to <主管>`「巡邏：#N 提醒 <誰> 2 次都沒動（<為什麼>：<標題或行動>），請改派或決定」。交了之後一樣 `--idle` 分鐘內不再交；有人在卡上寫一行就重新數。之前沒人理的行動整晚一直被問。`ask`、`meet` 照舊。
- `kit office patrol --json` 每一項最後多了 `nudged`（連著問了幾次）、`escalated`（會交給主管）。

## 0.31.4（2026-12-07）

更新後要做：每台 `kit self-update`。

- 修：`kit office patrol` 不再把「還沒做完的行動全都在等事件」的卡列成 `idle`（也不 `--nudge`）。在等：有 `--wait`、還沒到、也沒過預計時間；`ask:`、`on:` 這種不限時的也算。之前像只剩一個行動等 `ask:` 的卡，巡邏一直說它很久沒有動靜。有一個行動沒在等（沒有 `--wait`、等的到了、或過了預計時間）就照舊算 `idle`；過了預計時間的照舊列 `overdue`。

## 0.31.3（2026-12-07）

更新後要做：每台 `kit self-update`。

- 修：`kit task stopcheck`（和 Claude 的 Stop hook）也列出別人接的卡上用 `--agent` 派給這一格的行動（`--agent` 是這一格的 agent 或這一格；還沒做完、等的都做完了、沒在等還沒到的事）。之前只看這一格接的卡，派給它的行動不會擋它停下來。這一格接的卡照舊（沒給 `--agent`、這一格記的也算）；會議還是只看這一格接的卡。

## 0.31.2（2026-12-07）

更新後要做：每台 `kit self-update`。畫面程式要讀 `progress` 先確認 `kit api` 至少 1.40。

- 新：`kit event ci <sha> queued|running|merged --note "排第 2，約 03:40"`：CI 的進度。對上的等不算到了、不叫醒、不寫討論串，只記最新的進度；`kit task show` 在等的後面寫「等 ci:34be41c（排第 2，約 03:40；3 分鐘前）」，`--json` 的 `wait` 多了 `progress`。對不到等的進度只記在 `events.tsv`。收到 `running` 時從那時起重算一次 eta 的長度，排隊久的不會被當成過了預計時間。
- 新：`--wait on:<名字>`、`kit event on <名字> <結果>`：沒有專門種類的事（例如 `on:home-core-upgrade`），名字完全一樣才對上，預設不限時間（可給 `--eta`）。
- 修：`kit office patrol --nudge --json` 有提醒時，stdout 和 stderr 合起來讀會多出「記在任務 #N 了」這種話；`--json` 現在只印 JSON。

## 0.31.1（2026-12-07）

更新後要做：每台 `kit self-update`。畫面程式要讀 `posted` 先確認 `kit api` 至少 1.39。

- 改：`kit self-update` 沒有核准紀錄時（例如開發用的電腦），裝的是 clone 的 upstream（例如 `github/master`）那個 commit，不是 clone 的 HEAD：還沒推上去、還沒過 CI 的 commit 不會被裝上來，clone 的分支和檔案也不動。印出裝了哪個 commit、本機 clone 多幾個 commit 沒裝。`install.sh --rev <commit>`、`install.ps1 -Rev <commit>` 裝指定的 commit。`kit status --json` 的 `self.commit` 是裝的那個 commit。
- 改：`kit event` 沒有行動在等時，不只記檔：記一行在相關的任務卡上（`--task`、說明裡的 `Task: N`、commit 的 `Task: N` trailer、曾經等過它的卡），找不到而有 `--channel` 就在那個頻道跟主管說一句。`--json` 多了 `posted`。

## 0.28.1（2026-12-06）

更新後要做：每台 `kit self-update`。畫面程式要用 `sign-message` 先確認 `kit api` 至少 1.35。

- 新：`kit pending sign-message <名字> <回答> [--at 時間] [--host 主機] [--json]`：印出這個回答要給 `herdr-sign` 簽的訊息（跟 `kit pending answer --sig` 驗的一字不差），不記任何東西。Herdr 的 Kit 面板用它：先在問的那台拿訊息，在 Mac 按指紋簽，再用同一個 `--at`、`--host` 回答。

## 0.28.0（2026-12-06）

更新後要做：每台 `kit self-update`。畫面程式要讀 `sign` 先確認 `kit api` 至少 1.34。

- 新：`kit pending add … --sign`：錢、金鑰、下單這種題目，要你在 Mac 按指紋簽才算數。`kit status --json` 的 `sign` 是 `true`，`kit pending` 多一行「要在 Mac 按指紋簽」。
- 新：`kit pending answer <名字> <回答> --sig <簽章> --at <時間> --host <主機>`：連同 `herdr-sign` 的簽章記下（`decisions.log` 多兩欄：任務編號、簽章）。要簽的題目沒有 `--sig` 不收（`need-sig`）；簽的那台 Mac 上簽章不對也不收（`bad-sig`）。
- 新：`kit decisions verify [--pub …] [--json]`：重組每筆要簽的決定的訊息，用釘住的公鑰（伺服器上的 `/etc/herdr/decision-sign.pub`）驗；簽章不對或沒簽的列出來，exit 1。驗的工具：`herdr-sign`，不然 `openssl`；Windows 用 .NET 內建的。

## 0.27.1（2026-12-06）

更新後要做：每台 `kit self-update`，再 `kit sync`（加上 Claude 的 Stop hook），Claude 要重開才會用到新的 hook。

- 新：`kit task stopcheck [--json]`：這一格接的任務上還有什麼要做：輪到它的行動（等的都做完了）、等它回的會議。
- 新：Claude 的 Stop hook（`kit task stopcheck --hook`）：agent 要停的時候，這一格的任務上還有事，就擋下來一次，請它做完用 `kit task act N k done` 標掉，或用 `kit task say N` 說在等誰再停。同一批事只擋一次，不會一直擋。Codex、omp 還沒有。
- 改：`kit office patrol --nudge` 不再問 `ask`（問你的事等了 1 小時）：那是在等你，不是等接的格子，問了只會一直吵主管。照樣列出來。

## 0.27.0（2026-12-06）

更新後要做：每台 `kit self-update`。畫面程式要讀 `meets` 先確認 `kit api` 至少 1.32。

- 新：任務上開會。`kit task meet <編號> --with a,b "題目"` 把題目送給那幾個 agent（1 到 6 個），請它們用 `kit task say <編號> --kind reply` 回看法（有選項就列出來、說建議哪個）；`kit task meet <編號> --close "結論"` 給最近一個開著的會議記下結論。`--json` 印會議編號和每個 agent 有沒有送到。
- 新：任務卡（`kit task list|show --json`、`kit status --json` 的 `tasks`）在 `acts` 後面多了 `meets`：`m`、`topic`、`with`、`open`、`at`、`replies`（已經回的 agent 數）；私人的在 `kit status --json` 裡是 `[]`。`kit task show` 列出「會議 #1：題目（a、b；回了 1/2；已結論）」。
- 新：`kit office patrol` 多了 `meet`：會議開了 2 小時（`--idle`）還有 agent 沒回。`--nudge` 把會議的問題再送給還沒回的 agent，同一段時間內只問一次。

## 0.26.0（2026-12-06）

更新後要做：每台 `kit self-update`。畫面程式要讀 `office` 先確認 `kit api` 至少 1.31。主管格：開一格 agent，`kit tab bind boss`（或在 `~/.config/agentkit/office.conf` 寫 `boss=<agent>` 換名字）。

- 新：`kit office say "一句話"`：丟一句話給主管。像 `kit task new` 一樣開一張任務卡（標題是那句話，最多 80 bytes；整句記成第一句話），再用 `hc send` 送給主管的格子（綁 `boss` 的那格），請它照辦公室流程：問清楚、寫目標和怎麼驗、拆行動派工。沒有主管格也會開卡，記一行「還沒有主管格」。
- 新：`kit office patrol [--nudge] [--idle 分鐘]`：巡邏，列出看起來卡住的任務：接了但 2 小時沒動靜、問你的事等了 1 小時、行動等的都做完 2 小時還沒開始。`--nudge` 用 `kit task say` 問接的格子「現在卡在哪？」，同一件事在這段時間內不會問第二次。
- 新：`kit status --json` 在 `tasks` 後面多了 `office`：`{"boss": "<agent>", "tab": "<格子>|null"}`。

## 0.25.0（2026-12-06）

更新後要做：每台 `kit self-update`。畫面程式要讀行動先確認 `kit api` 至少 1.30。

- 新：任務上的行動，A 的行動等 B 的行動，B 做完自動叫醒 A。`kit task act <編號> "行動" [--agent agent] [--after K]...` 記一個行動，印出編號（每張從 1 開始）；`kit task act <編號> <K> done` 記下 #K 做完了，等它（而且沒有別的要等了）的行動，記一行 `notice` 再用 `hc send` 叫醒那一格：`[#頻道 #編號] 輪到你了：<行動>（等的 #K 做完了）`。`--json` 印每個叫醒的有沒有送到。
- 新：任務卡（`kit task list|show --json`、`kit status --json` 的 `tasks`）在 `asks` 後面多了 `acts`：`k`、`text`、`agent`、`after`、`done`、`at`；私人的在 `kit status --json` 裡是 `[]`。`kit task show` 也列出行動。

## 0.24.0（2026-12-06）

更新後要做：每台 `kit self-update`。畫面程式要讀新欄位先確認 `kit api` 至少 1.29。

- 新：進度、等你的事掛到任務上。這一格接了任務（`kit task take`），或給了 `--task <編號>`：`kit note` 也寫一行 `note` 進那張任務卡；`kit pending add` 寫一行 `ask`（補充是那一筆的名字）；`kit pending answer` 回答時寫一行 `answer`。`history.tsv`、等你的事的檔案格式都不變。
- 新：JSON 多的欄位都放在最後：`kit note --json` 的 `task`（沒有是 `null`）；`kit status --json` 等你項目的 `task`；任務卡（`kit task list|show --json`、`kit status --json` 的 `tasks`）的 `asks`：還在等你回答的那幾筆名字。
- 改：`kit task done` 也把接了它的格子的 `tab.tsv` 裡的 `task` 清掉。
- 修：`kit task say` 同一句話連說兩次，第二次之前會被 `hc` 當成同一則不送；現在每一行用自己的 key，兩次都送。

## 0.23.0（2026-12-06）

更新後要做：每台 `kit self-update`。畫面程式要讀任務先確認 `kit api` 至少 1.28。

- 新：`kit task`：好幾個 agent（和你）一起做的一件事記成一張任務卡。`new` 開一張（頻道預設是資料夾的 git repo 名，`--to` 交給一個 agent，`--private`）、`list`／`show` 看、`say` 在上面說一句（先記下來，再用 `hc send` 送給接了它的格子，前面加 `[#頻道 #編號]`；`--kind notice` 只記不送）、`set` 改狀態（new、doing、review、verify、done）、頻道、標題、目標、怎麼驗證，`take` 這一格接下（`--off` 放下），`done` 做完並記一句下次怎麼改。存在 `~/.config/agentkit/notes/tasks/`，只往後加。
- 新：`kit status --json` 多了 `tasks`：還沒做完的任務，最多 30 張；私人的只給「（私人）」，不給最後一句。

## 0.22.0（2026-12-06）

更新後要做：每台 `kit self-update`。畫面程式要用新的先確認 `kit api` 至少 1.27。

- 新：`kit pending add … --choice A --choice B`：agent 等你時順便給選項（最多 6 個，每個最多 80 bytes）。`kit pending` 列出來，`kit status --json` 的等你項目多了 `choices`（沒有就是 `[]`）。
- 新：`kit pending answer <名字> [--] <你的回答> [--json]`：一鍵回答。回答記在 `~/.config/agentkit/decisions.log`（只加不改），有格子就用 `hc send` 告訴那個 agent「[你的回答] 問題：回答」，再拿掉這一筆。沒有這一筆：錯誤代碼 `not_found`。

- `kit pending answer` 的回答跟題目一樣最多 300 bytes，太長回 `too-long`，那一筆留著。
## 0.21.0（2026-12-06）

更新後要做：每台 `kit self-update`。畫面程式讀 `role` 的改讀 `agent`（`kit api` 1.26）。

- 改：0.20.0 新加的「角色」併回本來就有的 agent，不再是兩樣東西。`kit note --json`、`--history`、`kit status --json` 的等你項目裡的 `role` 改叫 `agent`；`kit note --history --role` 改成 `--agent <名字>`；`kit tab list|show --json` 拿掉 `role`（`agent` 本來就有）。
- 改：`kit tab bind <agent>` 寫在格子的 `agent`。記憶改放 `~/.config/agentkit/memory/<agent>/`，只有綁過的格子用它（`kit open --agent` 開的照舊用分頁自己的）。0.20.0 的 `roles/` 沒有人用過，不用搬。
- 新：`kit agent <名字> delete`：把這個 agent 從它的來源拿掉（git 有的用 git rm），再用 `kit push` 送出。給 Agents 面板的「刪除」用。

## 0.20.0（2026-12-06）

更新後要做：每台 `kit self-update`。畫面程式要讀新欄位先確認 `kit api` 至少 1.25。

- 新：`kit tab bind <角色> [--tab <分頁>]`：一格認領一個角色（角色就是 kit 的 agent）。這格的 Claude 下次開起來用角色的記憶（`~/.config/agentkit/roles/<角色>/memory/`，分頁原本的記憶複製過去，同名的以角色的為準），換一格認領同一個角色，記憶跟著走。也記下上面的 agent、資料夾和對話。
- 新：`kit note`、`kit pending` 記下寫的時候在哪一格（`KIT_TAB`，沒有就 Herdr 的 `HC_TERMINAL_ID`）和角色；`kit note --json`、`--history`、`kit status --json` 的等你項目多了 `tab`、`role`。`kit note --history --role <角色>` 看那個角色在任何格子寫過的。
- 改：有角色的格子記的 `kit pending`，agent 結束、格子重開都還在，留到 `kit pending done`（以前 agent 一結束就不算了）。沒有角色的照舊。

## 0.19.4（2026-12-03）

更新後要做：Windows 的電腦 `kit self-update`。

- 改（Windows）：0.19.3 讀不到開始時間就算分頁沒在跑，用系統管理員開的分頁從一般權限看也可能讀不到，`kit tab keep` 會把它清掉。現在讀不到時看那個程式：是 PowerShell（kit open 本身跑在裡面）就算還在跑，其他（例如系統服務拿到同一個編號）才算沒在跑。

## 0.19.3（2026-12-03）

更新後要做：Windows 的電腦 `kit self-update`。

- 修（Windows）：`kit tab list`／`kit tab show` 有時把已經關掉的分頁說成還在跑。Windows 會把結束的程序編號給新程式，如果拿到的是系統服務，kit 讀不到它的開始時間，以前就當成同一個；現在讀不到就算沒在跑。

## 0.19.2（2026-12-03）

更新後要做：每台 `kit self-update`。

- 改：用核准紀錄的帳號（例如 root）跑 `kit self-update`，抓不到最新的核准紀錄（沒網路、repo 連不上）時，以前只警告、照舊的清單跑完還是回 0（看起來像「已經是最新」）；現在停下來、回非 0，排程看結束碼就知道這次沒更新成。`kit sync` 照舊：抓不到就警告、用上次的清單。

## 0.19.1（2026-12-03）

更新後要做：每台 `kit self-update`。

- 修：用 Claude Code 背景工作（`claude --bg`，或在前端接上一個背景 session）的 agent，`kit context` 以前拿前端自己停掉的舊紀錄算（例如 27%、或 0），不是真正在跑的那個對話。現在前端的 `~/.claude/sessions/<pid>.json` 有 `parkedJobId` 時，改讀同一個 `jobId`、還在跑的 worker 的數字（`--detail` 也是）；worker 不在了就照舊。

## 0.19.0（2026-11-30）

更新後要做：每台 `kit self-update`。kit api 1.24。

- **agent 可以帶外掛**：agent 檔開頭加 `plugins: [名字, …]`（kit 來源裡的外掛，例如 `unslop`、`ponytail`）。`kit open --agent … --tab` 開的新分頁會複製一份，`kit run` 直接用來源那份，Claude 和 omp 用 `--plugin-dir` 帶進去；Codex 只能整個帳號裝外掛（`kit add plugin`），會說一聲。整個帳號或資料夾已經有的照舊不重複帶。
- `kit agent <名字> add|rm plugin <外掛>`、`kit check`（agent 寫的外掛要是來源裡有的）、`kit new agent` 的範本多一行 `plugins: []`。
- `kit agents --json`：`available` 多了 `plugin`，每個 agent 多了 `plugins`；`kit list --json --pid` 的 `here.agent` 也多了 `plugins`。

## 0.18.1（2026-11-28）

更新後要做：Windows 的電腦 `kit self-update`。

- Windows：`kit tab list|show` 的 `live`（分頁的工具還在跑）不會再把已經結束的分頁說成還在跑。Windows 很快就把結束的程序的 pid 給新的程序，kit 以前只看那個 pid 有沒有程序；現在 `kit open` 也記下程序的啟動時間，兩個都對得上才算。0.18.1 以前開的分頁沒有記，照舊只看 pid。`kit tab keep` 也因此會清掉這種分頁。

## 0.18.0（2026-11-28）

更新後要做：每台 `kit self-update`，再 `kit sync`。kit api 1.23。

- **`kit place` 拿掉了**：開 agent 一律用 `kit open <工具> --agent <名字>`（Herdr 的 Agents 面板拖 hello 就是這樣開，Kit mod 1.20 起）。以前放過的資料夾（例如 `~/hello`）下一次 `kit sync` 時變成普通資料夾：它那時有的規則、skill、MCP 都留著，變成這個資料夾自己的（`.agentkit` 裡列出來，之後照樣 `kit add|rm --dir` 改）；agent 的提示（`CLAUDE.md`／`AGENTS.md` 裡的）和工具限制（`.claude/settings.local.json` 的 deny、Codex 的 codex-guard、omp 的 `.omp/hooks/pre/kit.js`）拿掉。kit 會說一次是哪個資料夾。`kit list --json --dir` 的 `here.folder.agent` 一律是 `null`。
- **Windows：skill 的套件改成複製，不用 junction**。`kit install-deps` 裝好的 `node_modules`／`.venv`，每個放了這個 skill 的地方（帳號、資料夾、`kit run`）各複製一份（裡面有 `.kit-copy` 記著是哪一版；套件重裝了，下一次 `kit sync` 換新的）。原因：從 Windows 的 OpenSSH 開的程式、用 S4U 排程開的程式，Windows 不讓它跟著 junction 走（RedirectionGuard），skill 找不到套件，kit 也沒說。已經有的 junction 下一次 `kit sync` 換成複製。Mac、Linux 照舊用連結。
- `kit check` 不再說「tools.only 在 Claude 是把其他內建工具寫進 deny」（那是 `kit place` 的做法；`kit run`、`kit open` 用 Claude 的 `--tools`）。

## 0.17.3（2026-11-27）

更新後要做：`kit self-update`（每台）。

- 「有改動 30 分鐘還沒送出」的 Herdr 提醒改叫 `notice.kit-unsent`（原本 `notice/kit-unsent`）。Herdr core 的文件名稱跟終端機名稱同規則、不能有 `/`，舊名字一直寫不進去，提醒從來沒出現；手機 App 已經改看 `notice.<名字>`。

## 0.17.2（2026-11-27）

更新後要做：Windows 的電腦 `kit self-update`。Mac、Linux 不用。

- Windows：主控台是 UTF-8 時（`chcp 65001`，或 Windows 設定開了「使用 Unicode UTF-8」），kit 交給 git 的檔案清單前面多了 BOM，第一個檔找不到：不是 git repo 的來源算不出版本，`kit add|rm|sync` 也沒告訴開著的 agent。
- Windows：git 設了 `core.autocrlf=true`（Git for Windows 的預設）時，規則和 MCP 的 `installed` 照 CRLF 的檔案算，跟 `version` 永遠對不上（一直像「這台還沒同步」）。現在跟 unix/kit 一樣用 `git hash-object` 算。
- Windows：「有改動 30 分鐘還沒送出」的 Herdr 提醒，中文變成問號。
- Windows：kit 等太久要停掉的程式（問 Claude 的 context、檢查簽章的 ssh-keygen、Codex）在不能問 WMI 的帳號停不掉（`taskkill /T` 要問 WMI），現在不問 WMI。簽章不對時 ssh-keygen 會卡好幾分鐘（錯誤訊息寫進 pipe 時卡住），現在它的錯誤訊息直接丟掉。

## 0.17.1（2026-11-27）

更新後要做：Windows 的電腦 `kit self-update`。Mac、Linux 不用。

- Windows：Claude 每次送出時 kit 的提醒（context 快滿要寫 HANDOFF.md）在有些帳號會逾時（`kit.ps1 handoff-hook timed out after 5s`，紅字）。原因是找 Claude 的程式要問 WMI，有些帳號問了要等 5 秒才被拒。現在改用 Claude 給的對話 ID 找 status line 的記錄，不問 WMI。

## 0.17.0（2026-11-26）

更新後要做：每台跑 agent 的電腦 `kit self-update`（Windows 也要）。Herdr 那邊還沒改成用它之前，什麼都不會變。

- `kit open claude|codex|omp --tab <分頁>`：每個分頁自己一份規則、技能、MCP、外掛、Claude 的記憶，同一個資料夾開好幾個也各自獨立。
  `--agent <名字>`：新的分頁一開始放那個 agent 的；`--tab-env <變數>`：分頁名稱從環境變數拿（Herdr 的 `HC_TERMINAL_ID`）。
  資料夾或整個帳號已經有的不重複帶。macOS、Linux 最後把自己換成工具（exec）；Windows 開工具等它結束。
- `kit add|rm --tab <分頁> <種類> <名字>`：只改這個分頁；下面已經有的不讓加（錯誤代碼 `below`）。
- `kit tab list|show [--json]`、`kit tab rm <分頁>...`、`kit tab keep [<分頁>...]`：給畫面程式看三層各有什麼、分頁關掉時清掉（kit api 1.22）。
- `kit run` 改走同一套程式（行為不變）。

## 0.16.0（2026-11-26）

更新後要做：每台 `kit self-update`（Windows 也要）。

- `kit agents --open --json`：這台開著的 agent（Herdr），每個一筆 `{address, tool, waiting, busy}`：哪個在等你（`blocked` 10 分鐘以上、做完了最後一句在問你、你看過了還沒回、它記了 `kit pending`；`hot`：等了 10 分鐘以上）、做完了但自己的背景 shell 或子 agent 還在跑（`busy`）。跟 Herdr 的 Kit 面板同一套判斷，以前只有桌面的面板算得出來，手機現在透過 `machine.exec` 叫它就拿得到（kit api 1.21）。

## 0.15.0（2026-11-26）

更新後要做：每台 `kit self-update`（Windows 也要）。Herdr core 有 `hc doc` 的版本才看得到提醒。

- `kit list --json` 的來源多了 `dirty_since`：kit 第一次看到這個來源有東西要送（`changed` 不是空的）的時間（毫秒），記在 `~/.config/agentkit/unsent.tsv`，跨次執行都一樣；送完是 `null`（kit api 1.20）。
- 有改動 30 分鐘還沒送出時，`kit list --json` 順便在 Herdr 寫一份提醒（`hc doc set notice/kit-unsent`：「Kit 來源還沒送出」「<來源> 有改動 N 分鐘還沒送出：其他機器拿不到（kit push --to <來源>）」），2 小時後還沒送再提醒一次。以前只有 Kit 面板開著時才提醒，手機、沒開面板的時候都不會。hc 沒有 `doc`（舊的 Herdr core）就不提醒。

## 0.14.0（2026-11-26）

更新後要做：每台跑 agent 的電腦 `kit self-update`（Windows 也要）。Herdr core 有 `hc send --queue` 的版本，在忙的 agent 才會排隊收到；舊的只送給閒著的。

- `kit add`、`kit rm`、`kit sync`（自己打的、Claude 開啟時自動的）改到開著的 agent 用的東西時，kit 自己告訴這台每個開著的 agent，跟 Herdr 的 Kit 面板同一張表：要 `/reload-plugins` 的送 `/reload-plugins`，拿掉的、`kit add` 加的規則送一句話；要重開才讀得到的不幫你關，記一筆 `kit pending`（`relaunch`）等你同意。在忙的 agent 用 `hc send --queue --key reload` 排隊，它停下來才送。以前只有在 Kit 面板按的才會告訴，自己打的指令、手機、自動的同步都不會。
- `--json`：最後印出告訴了誰（`agents`：`address`、`tool`、`need`、`sent`、`queued`；kit api 1.19）。`--no-tell`：這次不說（Kit 面板自己也送的話用它，免得送兩次）。

## 0.13.0（2026-11-23）

更新後要做：每台 `kit self-update`，再打一次 `kit sync`（把現在的規則、MCP 存成 kit 自己的那份）。

- **預設不換**：自動的同步（Claude 開啟時）、`kit add`／`kit rm`、`kit place` 順便做的同步，只裝新加的、拿掉不要的，這台已經在用的規則、技能、MCP、外掛都不換。要換：`kit sync --only <種類>:<名字>`（四種都可以）只換那一個，自己打 `kit sync` 全部換。
- 規則和 MCP 改成 kit 先存一份（`~/.config/agentkit/store/`）再給工具。Claude 的規則也改讀這一份，以前是直接讀倉庫裡的檔、倉庫一改就生效，現在要同步那一條才生效。
- `kit hold` 四種都可以固定，固定了連 `kit sync` 都不換。
- `kit list --json`：Claude 的規則的 `installed` 是 kit 存的那份的指紋（kit api 1.18）。

## 0.12.0（2026-11-23）

更新後要做：每台 `kit self-update`（Kit 面板的「固定在這一版」「只同步這個」要這一版）。

- `kit hold skill|plugin <名字>`：把這台現在用的那一版固定住，之後 `kit sync`（包括 Claude 開啟時自動的）都不換它；`kit hold … --off` 取消。規則和 MCP 不能固定（Claude 直接讀來源裡的規則檔；它們是你自己寫的）。
- `kit sync --only skill:<名字>`（或 `plugin:<名字>`）：只把那一個換成來源現在的，別的都不動；固定的也可以這樣換（換完還是固定，固定在新的）。
- `kit list --json` 的 `held`：固定了是 `true`，沒有是 `null`（kit api 1.17）。
- Windows：`kit add skill a b` 一次加兩個以上時，`machine.yaml` 會被寫成一個錯的名字（`skill:askill:b`），修好了。之前這樣加過的，打開 `~/.config/agentkit/machine.yaml` 看 `added` 那行，有黏在一起的名字就重新 `kit add`。

## 0.11.0（2026-11-23）

更新後要做：有用 `kit collect` 收別人技能的電腦 `kit self-update`（Kit 面板的「看改了什麼」要這一版）。

- `kit outdated --diff <名字>`：收來的技能從你收的那一版到原作者現在，那個資料夾改了什麼：每個 commit（日期、說明）、改了哪些檔、各加減幾行；加 `--file <檔案>` 看那個檔的差異。只下載收的那一版之後的歷史和要比的檔案（不下載整個 repo），一小時內再看不用重抓。`--json` 給畫面程式（kit api 1.16）。Mac 和 Windows 都有，輸出一模一樣。

## 0.10.2（2026-11-23）

更新後要做：有用 `kit collect` 收別人技能的電腦 `kit self-update`；Kit 面板「收來的」那一行按 ⟳ 重查。

- `kit outdated`：只有技能自己的資料夾（或原作者 repo 最上層的授權檔）真的有改，才算「有新版本」。以前原作者 repo 裡任何地方有新的 commit（改 README、改別的技能），從那個 repo 收的每一個都算新版：這台本來 72 個，實際有改的是 11 個。kit 只抓兩個版本的資料夾結構來比，不下載檔案內容（GitHub 上一個 repo 不到一秒）；抓不到或比不出來時照舊算新版。文字版會寫「最新（原作者改的是 repo 裡別的地方）」。
- `kit outdated` 同一個網址只問原作者一次（以前每個技能各問一次）：這台從 67 秒變 27 秒。Mac 和 Windows 都是。

## 0.10.1（2026-11-23）

更新後要做：Mac 上 `kit self-update`。別的電腦（Linux、Windows）不會遇到這個問題，可以晚點再更新。

- 修：Mac 上剛開的 agent，Kit 視窗有時說它「用 root 帳號跑，看不到」，context 標籤也寫「root · 看不到」：`kit list --pid` 和 `kit context` 找 agent 底下別的帳號的程式時，把 Claude 狀態列剛結束的 `ps`（macOS 顯示成 `(ps)`，是 root 的）也算進去；現在不算結束中的程式。Kit 視窗、context 標籤和手機 App 都是讀 kit 給的答案，所以更新 kit 就好，不用換 App。

## 0.10.0（2026-11-22）

更新後要做：每台 `kit self-update`（Windows 也要），再 `kit sync`（Claude 的 MCP 第一次搬進 kit 的外掛 `kit-mcp`）；開著的 Claude 打 `/reload-plugins`。root 這類只用核准版本的帳號：先在 Mac 上 `kit approve`。

- `kit sync`：kit 放的 skill 副本已經跟來源的新版一模一樣（新版從別的地方進來，例如另一個工具或手動複製）時，不再說「被手動改過」跳過它，而是當成 kit 的、記下新版。
- Claude 的 MCP 改放在 kit 自己的外掛 `kit-mcp`（一個資料夾的：`kit-mcp-<編號>`），改了打 `/reload-plugins` 就生效，不用重開。kit 原本寫在 `~/.claude.json` 的會搬過去；Claude 比 2.1.330 舊或裝外掛失敗，照舊寫在 `~/.claude.json`。工具名稱變成 `mcp__plugin_kit-mcp_<名字>__…`，擋掉的工具兩種名字都寫。Windows 還沒做，照舊寫在 `~/.claude.json`。
- `kit list --json` 多了 `claude_mcp`：`plugin`（打 `/reload-plugins`）或 `config`（要重開），畫面程式照它選（kit api 1.15）。
- `kit sync --dry-run` 不再動你這台的來源：以前它會先把來源 clone 換到最新（root 是換到核准的版本），規則就跟著換了；現在在一份暫存的複本裡抓最新的來看，看完就刪，`kit sync --expect` 才真的換。
- 被擋下的東西刪掉之後：`kit list` 不再列出它（以前要等下次 `kit sync`）；`kit sync` 說「已經刪掉了，不用再擋」，不再說成「現在是 kit 的」。Windows 的 `kit sync` 在 `~/.codex/skills` 只剩 `.system` 時不再中斷。
- 修：用 `sudo -i` 跑的 agent（例如 root 那格），`kit context` 以前會拿同一個資料夾裡別的 agent 的對話來算，Kit 視窗和手機顯示的是別人的 context %；現在讀不到就不給數字，並寫出是哪個帳號、為什麼（`user`、`why`，`--detail` 也是），畫面照著顯示。那個帳號如果把細項放在這個帳號讀得到的地方（`/var/lib/kit-root-view/context-<它的 agent 的 pid>.json`，五分鐘內寫的；`KIT_ROOT_VIEW` 可換資料夾），就回那份，多 `user` 和 `age`（幾秒前）。
- `kit list --pid` 快很多（Kit 視窗每幾秒問一次）：以前每次都把那個 agent 的整個對話紀錄從頭掃一遍（一個開了幾天的 Claude 對話有幾百 MB，一次 18 秒），現在記下每個紀錄讀到哪裡（`~/.config/agentkit/cache/used/`），只讀新寫的（0.9 秒）；中文說明檔每個來源只讀一次。Mac 和 Windows 都是。
- `kit list --json` 又快很多（Kit 視窗每次加、刪之後都要等它；這台 Mac 約 6 秒變 1.7 秒，輸出一模一樣）：每個項目的中文說明以前是在整份 `descriptions-zh.txt` 裡用 bash 找（一百多個項目要好幾秒），現在開頭一次對好；中文說明是不是最新的，一次用一個 git 算完，不是每個項目跑一次；每個項目也少跑好幾個小程式（找來源、讀 skill 要什麼程式、`--dir` 的那一段）。只改了 Mac／Linux 版，Windows 版本來就不會這樣慢。
- Windows 的 kit（kit.ps1）跟上 0.9.0 的版本：`kit list --json` 的 `version`、`installed`、`upstream`、`held`、`loaded`，`kit collect --dates`，跟 Mac 版逐字一樣。

## 0.9.0（2026-11-21）

更新後要做：每台 `kit self-update`（Windows 也要），再 `kit sync`（第一次 sync 記下每一項這台裝的是哪一版）。收過東西的來源，維護者跑一次 `kit collect --dates`（每個來源各一次，`--to <來源>`），再 `kit push`。畫面程式要顯示版本：先確認 `kit api` 至少 1.14。

- 每個規則、技能、MCP、外掛都看得到版本，寫的人什麼都不用做：`kit list --json` 每一項多了 `version`（來源最新的那一版：內容的指紋、最後改的日期、那天第幾次改、commit 和訊息、有沒有還沒送出的改動）、`installed`（這台的 Claude、Codex、omp 各用哪一版、從什麼時候開始）、`upstream`（收來的：原作者那個 commit 和它的日期、收進來的日期）、`held`（這一版一定是 `null`）。「最新」是上次 `kit sync` 抓到的遠端那一版，所以這台的 clone 還沒更新也看得出「這台還沒同步」。欄位和指紋怎麼算寫在 README「給程式讀的介面」（`kit api` 1.14）。
- `kit list --json --pid <程式編號> [--tool claude|codex|omp]` 每一項多了 `loaded`：那個 agent 讀到的是新的還是舊的。規則、MCP、外掛看 agent 開始的時間，技能看這次對話是不是在換版之前就讀過它。
- `third_party.lock` 多一欄：原作者那個 commit 自己的日期（`kit collect` 收的時候寫）。以前收的用 `kit collect --dates [--to 來源]` 補一次：只跟原作者要那一個 commit，不下載檔案；問不到的留空，畫面程式顯示收進來的日期。舊的 lock 照樣能用，舊的 kit 讀新的 lock 也沒事。
- `kit outdated --json` 還沒給原作者現在那個 commit 的日期（要多下載一次，之後再說）。

## 0.8.0（2026-11-21）

更新後要做：每台 `kit self-update`（Windows 也要）。畫面程式要顯示資料夾的外掛：先確認 `kit api` 至少 1.13。

- 外掛可以只加到一個資料夾：`kit add --dir <資料夾> plugin <名字>`（`kit rm --dir …` 拿掉）。Claude 用它自己的 `--scope local` 裝（寫在 Claude 專案的 `.claude/settings.local.json`，git 不記；資料夾在 git repo 裡面時，整個 repo 開的 Claude 都有，kit 會說），omp 用它自己的 `--scope project` 裝（寫在那個資料夾的 `.omp/plugins/`）。kit 不改 git 有記錄的檔案：那種情況那個工具就不裝，kit 會說。
- Codex 只能整個帳號裝：在那個資料夾開的 Codex 沒有這個外掛，kit 加的時候會說；要 Codex 也有就 `kit add plugin <名字>`。
- `kit sync` 照常：來源換版本就在那個資料夾重裝；`kit uninstall` 也會拿掉。kit 在資料夾裝的外掛算 kit 的，不會被「只能透過 kit」擋掉。整個帳號的外掛跟以前一樣。
- `kit list --json --dir` 多了 `here.folder.plugins`：每個資料夾外掛哪些工具已經裝好、和「Codex 只能整個帳號裝」（`kit api` 1.13）。

## 0.7.5（2026-11-20）

更新後要做：每台 `kit self-update`（Windows 也要）。

- Claude 打 `/compact` 壓縮後，畫面程式（Herdr、手機 App）的 context 用量馬上變成壓縮後剩的量，不會一直停在壓縮前的數字（例如 91%）等到 Claude 下一次回話。數字來自壓縮紀錄裡「壓縮後剩多少」；Claude 一回話就換回狀態列給的數字。

## 0.7.4（2026-11-19）

更新後要做：Mac、Linux 上 `kit self-update`。Windows 不用（kit.ps1 本來就對）。

- Kit 面板的「方案用量（omp）」不會再一直停在很久以前的數字（例如「897 分鐘前的數字」）。kit 在背景問 `omp usage` 時如果中途被中斷，會留下一個裡面還有暫存檔的鎖；以前清舊鎖用的方法刪不掉有東西的資料夾，鎖就一直在，之後再也不問 omp。現在舊鎖（超過 2 分鐘）連裡面的東西一起清掉，下一次就會重新問。
- 已經卡住的電腦：更新後下一次打開面板（或 `kit usage`）就會自己恢復，不用做別的。

## 0.7.3（2026-11-18）

更新後要做：Linux 上 `kit self-update`，再 `kit sync`；之前 `kit add mcp` 時看到「free(): double free detected in tcache 2」的，再打一次 `kit add mcp <名字>`（例如 `kit add mcp codegraph`）和 `kit sync`。macOS、Windows 不用更新。

- Linux：awk 是 GNU Awk 5.2.1 的電腦（Debian、Ubuntu 預設的 awk，root 也一樣）不會再印「free(): double free detected in tcache 2」、「Aborted (core dumped)」。kit 讀 MCP 的 yaml 時，沒有網址（url）的 MCP 會讓這版 gawk 自己當掉，`kit add`、`kit sync`、`kit list`、`kit check` 每次都會碰到：MCP 的套件版本、要設的環境變數、`kit check` 找寫死的密碼都少算了。和 `~/.claude.json` 大小無關。mawk、BusyBox、macOS 的 awk 本來就沒事，輸出一字不差。
- `kit add mcp codegraph` 之後還是被擋（Claude 的 `deniedMcpServers` 還有它、`kit list --json` 的 blocked 還列著）：是 `~/.claude.json` 裡還有你自己加的同名 codegraph，kit 不動你自己的，所以照樣擋。先 `claude mcp remove codegraph -s user`，再 `kit sync`，就換成 kit 的、不再擋。

## 0.7.2（2026-11-18）

更新後要做：`kit self-update`。

- `kit list --json`（Kit 面板）快很多：電腦很忙時（load 50～250）從 30～57 秒降到 10～23 秒，用的 CPU 時間約剩三分之一。每個 skill、規則不再各自重新讀來源清單、狀態檔、kit.yaml，也少開很多小程式。輸出一字不差。
- 不是 0.7.0 的擋下功能造成的：0.6.16 一樣要 40 秒。`blocked` 一直是讀 `kit sync` 存下的 blocked.tsv，`kit list --json` 不會重新掃各工具的設定（測試確認）。

## 0.7.1（2026-11-18）

更新後要做：Windows 上 `kit self-update`，再 `kit sync`。macOS、Linux 只有 git 設了 `core.autocrlf=true` 的要更新。

- Windows：用簽核版本（`kit init --approvals`）的電腦不會再一直說「核准紀錄的簽章不對」。兩個原因都修了：Git for Windows 預設（`core.autocrlf=true`）把 `approved.txt` 和簽章換成 CRLF 放出來，簽的是 LF，現在 kit 驗簽章、讀 serial 和版本時不看 CR（Mac、Linux 的 kit 也一樣改了）；Windows 內建的 ssh-keygen 從管線讀資料會讀錯，現在改成用 cmd 把檔案直接接到它的標準輸入。
- Windows：`kit agents --json` 遇到不是 git 的來源資料夾，不會再停在「fatal: not a git repository」（Windows PowerShell 把 git 的錯誤訊息當成錯誤）。`kit check --ci`、`kit self-update`、`kit collect` 裡的 git 也一樣。
- Windows：`kit check` 不會把捷徑（symlink）的規則多算一個「是空的」。
- Windows：從標準輸入貼 MCP 設定寫成 `kit new mcp --config --look`（`--config` 後面不寫檔案）。Windows PowerShell 傳不了單獨的 `-`，`--config -` 在 kit 開始前就出錯。

## 0.7.0（2026-11-18）

更新後要做：`kit self-update`，再 `kit sync`，**看它列出擋下了什麼**。要用的收進 kit（下面）。Windows 版一樣（公司管理員的資料夾是 `C:\Program Files\ClaudeCode\`、`%ProgramData%\OpenAI\Codex\`）。

**公司的不動，其他的 skill、MCP、外掛只能透過 kit 載入。** 沒有開關，每個用 kit 的人、每台電腦都一樣。
- 從這版起，每次 `kit sync`（包括開 Claude、Codex、omp 時自動跑的那次）會讓 Claude Code、Codex、omp **不載入**不是 kit 放的、也不是公司的 skill、MCP、外掛。檔案不刪不搬，只改各工具「載入什麼」的設定。
- **會被擋的**：帳號裡自己裝的 skill（`~/.claude/skills/<名字>`、`~/.agents/skills`、`~/.codex/skills`、`~/.omp/agent/skills`，例如 `npx` 裝的）、自己加的 MCP（`~/.claude.json`、`~/.codex/config.toml`、omp 的 `mcp.json`）、從 marketplace 裝的外掛（官方的也算），和專案裡沒 commit 進 git 的 skill、`.mcp.json`。專案只看開工具時所在的那個、和 `kit add --dir`／`kit place` 過的。
- **不會擋的（公司的）**：Anthropic、OpenAI、omp 自己的（Claude 同步下來 `source` 是 anthropic 的 skill、claude.ai 的 connector、Codex 的 `~/.codex/skills/.system`）；公司管理員放的（要 root 的系統資料夾、Team／Enterprise 組織同步的 skill）；專案 commit 進 git 的。kit 放的當然也不擋。
- **被擋下的去哪裡看**：`kit sync` 擋下新的東西時列出來；全部在 Kit 面板、`kit list --json` 的 `blocked`（`kit api` 是 1.12）。
- **要繼續用**：收進自己的來源再加。有原本網址的：`kit collect <網址>`；沒有的：`kit new skill <名字> --from <資料夾>`；然後 `kit add skill <名字>`。原本的資料夾剛好是 kit 要放的地方（例如 `~/.claude/skills/<名字>`）時，kit 先備份到 `~/.config/agentkit/backups/skills/` 再換成 kit 的（以前是跳過）。
- 你自己寫的設定不會不見：kit 只拿掉它自己寫的那幾項，原本的值記著，收進 kit、`kit uninstall` 時放回去。各工具用的設定見 README「公司的不動，其他只能透過 kit」。

## 0.6.16（2026-11-18）

更新後要做：Windows 上 `kit self-update`，再 `kit sync`。macOS、Linux 不用。

- Windows：`kit sync` 不會再中途停在「當檔案已存在時，無法建立該檔案」。kit 換掉自己的記錄檔（`state.tsv`、`machine.yaml`、要顧的資料夾清單、等你的事、進度、狀態列的用量）時，以前是先刪舊檔再搬新檔；Windows Defender 剛好在掃舊檔時，刪除只是「排隊中」，搬新檔就失敗，還留下 `state.tsv.kit.<亂碼>` 暫存檔，嚴重時 `state.tsv` 不見。現在改用 Windows 的整檔替換（一步換過去，不先刪），換不了就複製過去。
- Windows：刪技能資料夾遇到「資料夾不是空的」（檔案還被掃描中）會等一下再試，不會刪一半、之後被當成「你改過的」。
- Windows：Codex 的工具限制（`tools.only`／`tools.deny`）、狀態列、交接提醒讀 Claude／Codex 給的資料時用 UTF-8。以前 Windows PowerShell 用主控台的編碼（中文 Windows 是 Big5）讀，資料夾名字有中文時路徑讀錯，Codex 的限制就沒套上。
- Windows：MCP 的 Python 環境正在被 Claude／Codex 用時，更新它會說「先關掉用這個 MCP 的 Claude／Codex 再試」，不是一串 .NET 錯誤。

## 0.6.15（2026-11-17）

更新後要做：`kit self-update`，再 `kit sync`。

- kit 不把 Python 的快取（`__pycache__` 資料夾、`.pyc`、`.pyo` 檔）當成技能的一部分。技能裡的 Python 程式跑過一次，Python 就會在旁邊寫這些檔；以前 `kit check`（`kit push` 前也會跑）每個都說「只能放文字檔」，什麼都送不出去，kit 也可能以為技能被手動改過。現在：
  - `kit check`、`kit push` 跳過它們：不擋、不送，也不列在「不會送」裡。
  - 不算改動：技能裡多了快取，`kit sync` 不會說「被手動改過」。
  - 不複製：kit 放技能、外掛（`kit sync`、`kit run`）、`kit new --from`、`kit update --from`、`kit collect` 都不帶它們。
  - 你資料夾裡的快取 kit 不刪，只是不管它。
- Windows 版一樣。

## 0.6.14（2026-11-16）

更新後要做：`kit self-update`，再 `kit sync`。

- 資料夾的 MCP（`kit add --dir`、`kit place`）開 Claude 就直接用，不再問「New MCP server found in this project」。以前 kit 只寫資料夾 `.claude/settings.local.json` 的 `enabledMcpjsonServers`，但 Claude 只在信任「這個資料夾本身」時才算數；只信任上層（例如家目錄）、資料夾又不是 git 時每次都問。現在 kit 也在 `~/.claude.json` 把這個資料夾設成信任（`projects["<資料夾>"].hasTrustDialogAccepted`），跟 Codex 那邊一樣。只給有 kit 放的 MCP 的資料夾；MCP 拿掉、`kit uninstall` 時改回原來的樣子。有人把信任關掉，下一次 `kit sync` 再打開並說一聲。`kit sync` 會補好已經放過的資料夾（例如 `~/gerrit`）。
- Codex：kit 放的 MCP（整個帳號的和資料夾的，`kit run` 也是）加上 `default_tools_approval_mode = "approve"`，叫它的工具不再每次問「Allow?」；團隊擋掉的工具照舊在 `disabled_tools`。開的時候本來就不問（kit 已經信任資料夾）。
- omp 不用改：開的時候和叫工具時本來就不問（`tools.approvalMode` 預設 `yolo`）。
- Windows 版一樣。

## 0.6.13（2026-11-16）

更新後要做：`kit self-update`，再 `kit sync`。

- MCP 的 `command`、`args` 裡的 `${HOME}`：kit 寫進各工具的設定（`~/.claude.json`、資料夾的 `.mcp.json`、omp 的 `mcp.json`、Codex 的 `config.toml`）時換成這台電腦的家目錄。omp、Codex 不會自己代換，以前照字面放進去，omp 開不起來（`MCP subprocess closed stdout before responding`）。`kit sync` 會改好已經放過的。Windows 換成使用者資料夾，`${USERPROFILE}` 也一樣換。其他的 `${變數}` 照原樣。
- 資料夾的 MCP 在 Claude 的 `/mcp` 被關掉（`.claude/settings.local.json` 的 `disabledMcpjsonServers`，比 `enabledMcpjsonServers` 優先）：`kit sync` 把 kit 放的那個拿出來、重新打開，並說一聲。
- Windows 版一樣。

## 0.6.12（2026-11-16）

更新後要做：`kit self-update`。

- `kit rm`：拿得掉只在某個資料夾清單裡的項目。整個帳號沒有、只有資料夾清單有時，會說是哪些資料夾，和要打的 `kit rm --dir <資料夾> …`。
- `kit push`：送外掛、`third_party.lock`、`descriptions-zh.txt` 時 commit 訊息不再是空的；刪掉的檔案也送得出去（以前 `git add` 一個不存在的檔案會整個失敗）。
- `kit list --json`：外掛多了 `parts`（裡面帶了哪些 skill、指令、agent、MCP，有沒有 hook）。`kit api` 是 1.11。Kit 面板的外掛那一列會寫「裡面有：6 個 skill（…）、hook」。
- Windows 版一樣。

## 0.6.11（2026-11-16）

更新後要做：`kit self-update`，再 `kit sync`。

- Codex 的 hook：kit 放進 `~/.codex/hooks.json` 的 hook（`kit sync --hook`、`handoff-hook`、`codex-guard`）新增或改過時，kit 先問 Codex 信任了沒有。已經信任就不再叫你打 `/hooks`；還沒信任才用 `kit pending` 提醒，你在 Codex 打 `/hooks` 信任之後，下一次 `kit sync` 收掉提醒。Windows 版一樣。

## 0.6.10（2026-11-15）

更新後要做：`kit self-update`。

- `kit used --pid <pid> [--json]`：那個 agent 這次對話用了哪些 skill、MCP，各幾次、最後一次在第幾則訊息之後。Claude、Codex、omp 都可以，Windows 版一樣。`kit api` 是 1.10。
- 畫面程式：Kit 面板「這個 agent 在用的」上面一行寫這次對話用了什麼，用過的那一列標「這次用了 N 次」，最後一則訊息之後用的再標「剛剛」。

## 0.6.9（2026-11-15）

更新後要做：`kit self-update`，再 `kit sync`。

**外掛（plugin）：跟原作者的裝法一樣，但從自己簽過的那份裝**
- `kit collect` 認得外掛（有 `.claude-plugin/plugin.json`）：整包收進 `plugins/<名字>/`，只收各家會讀的部分。`--skip` 拿掉不要的檔案（`plugin.json` 裡指到它的也拿掉），`third_party.lock` 記住，再收時照樣不收。
- `kit add plugin <名字>`、`kit rm plugin <名字>`：照 Claude、Codex、omp 自己裝外掛的方式裝到整個帳號，來源是 kit 在這台的外掛清單（`~/.config/agentkit/plugins`），不從原作者那邊裝，不自動更新。
- Codex 的外掛 hook：簽過的版本 kit 自己請 Codex 信任（Codex 算 hash、Codex 寫設定），不用再打 `/hooks`；沒簽的版本用 `kit pending` 提醒你。先裝後簽也行：簽好後下一次 `kit sync` 補做。簽章的那台（打過 `kit approve`）用它記住的核准紀錄和金鑰驗，不用另外設定。
- Windows 版的 kit 也讀核准紀錄了：`kit init … --approvals --signers`、只用簽過的版本、`kit status --json` 的 `approvals`／`approved`，跟 macOS、Linux 一樣。
- `kit list --json`：`kind` 多了 `plugin`，有 `needs`（hook 要的 node、python）。
- 畫面程式：Kit 面板多一個「外掛」分頁。
- 規則的說明：`kit list --json` 的 `description` 是規則檔第一行 `# ` 標題（以前是空的）。`kit new mcp` 的範本多一行 `description:`，寫這個 MCP 做什麼。
- 畫面程式：Kit 面板點一下 skill、規則、MCP、外掛那一列，展開完整說明，再點一下收起。
- 中文說明：`kit describe <種類> <名字> "<中文>"` 寫在來源的 `descriptions-zh.txt`，`kit list --json` 多了 `description_zh`，面板優先顯示中文（agent 還是讀原本的說明）。原本的說明改了就改回顯示原文，`kit describe --todo` 列出還沒翻的。`kit api` 是 1.9。
- `kit push` 也送收進來的外掛（`plugins/`）和 `descriptions-zh.txt`。

## 0.6.8（2026-11-15）

更新後要做：`kit self-update`，再 `kit sync`。

**收別人的 skill：同一個 repo 只下載一次**
- `kit outdated --json`：每個收來的 skill 原作者有沒有新版、連不連得到（`latest`／`new`／`unreachable`），畫面程式拿它一天查一次、標出來。
- `kit add skill a b c`、`kit rm skill a b c`：一次加（拿掉）好幾個；有一個名字不對就整個不做。`--dir` 還是一次一個。
- `kit collect` 可以直接貼瀏覽器上的網址（例如 `https://git.example.org/作者/repo/tree/main/skills/tdd`）：拆成 repo、分支和資料夾。之前會說找不到 repo。
- `kit collect` 下載的東西照 commit 留 60 分鐘（`~/.config/agentkit/cache/collect`）。`--look` 看過再一個一個收、一次收好幾個，都不再每個重新下載；原作者有新 commit 就重新下載（先用 `git ls-remote` 問）。

**簽章少打字**
- `kit approve` 記住上次用的核准紀錄和金鑰：之後打 `kit approve <來源的 clone>... --push` 就好，`--push` 連推一起做。
- `kit list --json` 多一個 `sign`：這台電腦簽過的核准紀錄、serial、核准了哪些 commit。畫面程式拿它說「已經簽了，等那台同步」。

**等你同意的事：找得到是哪一格**
- `kit pending add` 多記 agent 和它上面的程式（`kit status --json` 的 `up`），畫面程式拿它找 agent 在哪個終端機。用 `sudo` 開的（例如 root 的服務）也找得到。

## 0.6.7（2026-11-15）

更新後要做：`kit self-update`，再 `kit sync`。用 Codex 的話，下次開 Codex 打 `/hooks` 信任 kit 的 hook。

**omp 也拿得到 agent 的 MCP**
- `kit place … --tool omp`：資料夾的 `.mcp.json`（kit 本來就會寫）omp 也會讀（在這個資料夾本身開時；子資料夾裡開的讀不到），不再說「omp 只讀整個帳號的 MCP」。
- `kit run … --tool omp`：agent 的 MCP 放在一個暫時的 plugin 資料夾，用 `--plugin-dir` 給 omp（工具名字前面多 `kit:`）。

**Codex、omp 開啟時也會自動 `kit sync`**
- Codex：`~/.codex/hooks.json` 加上跟 Claude 一樣的 SessionStart hook，和 context 快滿時提醒寫 HANDOFF.md 的 hook（數字從 Codex 的對話檔讀）。Codex 要你在 `/hooks` 信任一次。
- omp：`~/.omp/agent/hooks/pre/kit.js`，每次開 session 在背景跑 `kit sync --hook`。
- omp 的 hook 模組也在你每次送出一句話前檢查 context：快滿時（80%、90% 各一次）提醒它先寫 HANDOFF.md、記 `kit note`，跟 Claude、Codex 一樣。
- `kit uninstall` 會拿掉這些。

**Codex：同一個資料夾開兩個，也認得出是哪一個**
- `kit context`、`kit files`：先看那個 Codex 程式開著哪一份對話檔（Herdr 用 `--no-daemon` 開的 Codex 一直開著它；kit 用 `lsof`／`/proc`），看不到才照舊用那個資料夾最新的一份。Windows 看不到程式開著的檔，照舊。

**omp：Windows 上找對話、面板列的檔、context 細項、方案用量**
- 沒有終端機可對的 omp（Windows 在 Herdr 裡就是這樣）：找那個程式啟動前後建立、之後還在寫的那份對話，不再只抓資料夾最新的。（Windows 上還沒實測。）
- `kit list --json --dir`（Kit 面板「這個資料夾另外會讀到的」）：照 omp 自己的規則標誰讀得到（實測過）：每一層資料夾 omp 只讀一份指示檔（`.omp/AGENTS.md` > `.claude/CLAUDE.md` > `.agents/AGENTS.md` > `AGENTS.md` > `CLAUDE.md`），`.claude/skills` 往上找，`.claude/rules/` 不讀。新列出 `.agents/AGENTS.md`、`.agents/skills`（Codex 和 omp）、最近一個 `.omp` 的 `RULES.md` 和 skills、`mcp.json`、`.omp/mcp.json`、`.codex/config.toml` 裡你自己的 MCP，和帳號的 `~/.agents/skills`、`~/.omp/agent/skills`、`RULES.md`、`mcp.json`。
- `kit context --detail`（omp）：指示檔、skills、MCP 照上面的規則估；`~/.claude/CLAUDE.md`、`~/.claude/skills` 不再算進去（omp 預設不讀）。
- `kit usage` 多一個 `omp`：`omp usage` 回報的各服務用量（anthropic、openai-codex…），kit 在背景每 5 分鐘問一次，只留數字。
- omp 的 context 上限：不再套用 Claude Code `settings.json` 的 `autoCompactWindow`（omp 不讀它），只看 omp 自己的模型清單，沒有才用 kit 的猜測。

**Codex 也照 agent 的工具限制（shell 和改檔）**
- `~/.codex/hooks.json` 多一個 PreToolUse hook（`kit codex-guard`）：Codex 跑 shell 指令、改檔案前問 kit，照團隊規定、`kit place` 放的資料夾（和子資料夾）的 agent、`kit run --tool codex` 的 agent 的 tools.only、tools.deny 擋（`Bash`、`Bash(git push:*)`、`Edit`、`Write`）。實測過 Codex 0.167 會照它的回答擋下來。
- `Bash(...)` 逐段比：`cd x && git push`、`$(git push)` 也擋。omp 的 hook 模組也改成一樣。
- Codex 其他的內建工具、別的工具的 `( )` 寫法擋不到，kit 會說。新的 hook 要在 Codex 打 `/hooks` 信任一次。

**omp 也照 agent 的工具限制（tools.only、tools.deny）**
- `kit place … --tool omp`：限制寫進資料夾的 `.omp/hooks/pre/kit.js`；`kit run … --tool omp`：`--tools` 只開 agent 要的工具，deny 用一個暫時的 `--extension`。
- 團隊規定一定要擋的（required 的 deny），寫進 `~/.omp/agent/hooks/pre/kit.js`，每個 omp 都擋。
- Claude 的工具名字換成 omp 的（Read → read、Bash → bash 和 eval…）。`Bash(git push:*)` 這種照擋；別的工具 `( )` 的寫法 omp 擋不到，kit 會說。

**自己私人的來源可以寫私密字（`private: true`）**
- 來源的 `kit.yaml` 寫 `private: true`（這個來源永遠不公開，例如只推到自己私人主機的）：`kit check` 不再拿 `~/.config/agentkit/private-words.txt` 查它的內容和檔名，送出不會被「有不該公開的字」擋下。沒寫的照舊查；`kit export-self` 一樣會查。
- Windows（kit.ps1）：私密字清單只有一個字時，`kit check` 不會再出錯。

## 0.6.6（2026-11-15）

更新後要做：`kit self-update`。kit api 還是 1.7。

**`kit context` 也會說 Codex 撞到用量上限、幾點恢復**
- Codex 撞到方案的上限停下來、還沒繼續時，跟 Claude 一樣多一個 `limit`。kit 看的是它對話檔裡最後一次的用量（`rate_limit_reached`）。
- `kind` 多一種 `monthly`（Codex 免費方案是 30 天一個時段）。工作區額度用完沒有恢復時間，不算。

**`kit context --detail` 對很長的 Claude 對話快一倍**
- 很長的對話（幾百 MB）以前要 7 秒左右，現在約 3.5 秒，數字一樣。
- 問 Claude Code 各部分用量和讀對話檔改成同時做；只讀最後一次壓縮之後的部分，用位元組搜尋找起點（macOS 上不再用很慢的 `tail -c`）。Windows（kit.ps1）也一樣。

## 0.6.5（2026-11-15）

更新後要做：`kit self-update`。kit api 變成 1.7。

**看方案用了多少：`kit usage`**
- 印出 Claude 和 Codex 這個帳號 5 小時、每週的用量（%）和幾點重置。Claude 的是 kit 狀態列每次更新時存下來的（要 kit 的 statusLine），Codex 的從它最新的對話檔讀。
- 畫面程式（Herdr）拿來顯示用量。

**`kit context` 會說 Claude 撞到用量上限、幾點恢復**
- Claude 撞到上限停下來、還沒人叫它繼續時，多一個 `limit`（`until`：幾點恢復，`kind`：哪一種上限）。Herdr 拿來提醒你，時間到了替你打「繼續」。
- 沒撞到時跟以前一樣，沒有這個欄位。

## 0.6.4（2026-11-14）

更新後要做：`kit self-update`。kit api 還是 1.6。

**`kit context` 不會再拿到同一個資料夾裡別的 Claude 的數字**
- 沒有 kit 狀態列的 Claude（例如關掉 hook 的），以前直接讀那個資料夾裡最新的對話紀錄；兩個 Claude 在同一個資料夾，就會拿到另一個的模型和 context %（Herdr 標題列、關係圖卡片跟著錯）。
- 現在先照 `~/.claude/sessions/<pid>.json` 找它自己的那一份，找不到才用最新的。

## 0.6.3（2026-11-14）

更新後要做：`kit self-update`。kit api 變成 1.6。

**`kit status --json` 多了 `pending`：在等你的事**
- 等簽章：用核准紀錄的帳號（例如 root），來源上次 `kit sync` 抓到的新 commit 還沒核准，就列在 `pending`（`kind: "sign"`，「X 有 N 個新 commit 等核准」、從什麼時候開始等）。簽章還是在 Mac 親手做。
- 等你同意：新指令 `kit pending add "要你同意：…" [--id 名字]`，agent 或服務在等你點頭時記一筆，`kit pending done <名字>` 拿掉，`kit pending` 列出來。列在 `pending`（`kind: "owner"`）；記的 agent 結束了就不列。
- 畫面程式（Herdr 的關係分頁）拿來提醒「等你簽」「等你同意」。root 這種畫面程式問不到的帳號，寫給你讀的 `kit status --json` 檔案裡就有。
- 沒有在等的是 `[]`。

## 0.6.2（2026-11-14）

更新後要做：`kit self-update`、`kit sync`（Claude 的 `settings.json` 會多一個 `UserPromptSubmit` hook）。kit api 還是 1.5。

**先看 skill 會怎麼改：`kit sync --dry-run`**
- 列出每個 skill 會新增、更新、拿掉、跳過（你改過的、不是 kit 放的），或先備份再換（`--force`），不改任何檔案，最後給一個雜湊。
- `kit sync --expect <雜湊>`：kit 重算一次，清單一樣才動手；中間來源更新了、或你又改了某個 skill，就什麼都不改，請你再看一次（錯誤代碼 `plan-changed`）。
- 只管 skill；rule、MCP 等照常更新。

**context 快滿時先交接（Claude）**
- context 到 80%、90% 時各提醒 Claude 一次：先寫 `HANDOFF.md`、`kit note` 記進度，再跟你說可以換新的 agent 接手或 `/compact`。
- 要有 kit 的 statusLine（用它存的數字）。Codex、omp 沒有這種 hook。

## 0.6.1（2026-11-14）

更新後要做：`kit self-update`、`kit sync`（Codex 的 `config.toml` 會多一段 `[sandbox_workspace_write]`），開著的 Codex 重開。kit api 變成 1.5。

**Codex 在沙箱裡也能 `kit note`**
- Codex 的沙箱不讓它看其他程式（`ps`），也不准寫 `~/.config/agentkit`，所以 0.6.0 的 `kit note` 在 Codex 裡會說「找不到上面的 agent」。
- 現在：kit 在 Codex 的設定加上 `writable_roots`（只開放 `~/.config/agentkit/notes` 這一個資料夾），沙箱裡的 `kit note` 記在那個 Codex 對話名下；畫面程式用 Codex 的程式編號問，照樣找得到。
- 你自己的 `config.toml` 已經有 `sandbox_workspace_write` 的話，kit 不動它，說一次請你自己加。
- 給程式讀：`kit note` 的 JSON 多了 `session`（Codex 對話編號），`--history` 裡這種的 `pid` 是 `null`。

**Codex 自己加的設定不再被 kit 洗掉**
- Codex 新增設定（例如你按「信任這個資料夾」時的 `[projects."…"]`）會加在 `config.toml` 最後面，剛好落在 kit 管的那段裡，以前下次 `kit sync` 就把它洗掉，Codex 又問一次。
- 現在 kit 記得自己上次寫了什麼（`~/.config/agentkit/codex-block.toml`），不是它寫的就搬到那段外面，說一聲。第一次更新時 kit 還沒記錄，只認 `[projects."…"]` 是 Codex 的。`kit uninstall` 也會留著這些。

## 0.6.0（2026-11-14）

更新後要做：`kit self-update`；想讓 agent 自己寫進度，要有一條教它什麼時候寫的 rule：來源裡有 `progress-note` 的話 `kit add rule progress-note`。kit api 變成 1.4。

**agent 寫自己做到哪：`kit note`**
- agent 在自己的 shell 跑 `kit note "剛做了什麼；下一步"`，kit 記在那個 agent 名下。同時開好幾個 agent 時，畫面程式（例如終端機每一格的標題列）可以顯示每個做到哪。
- `kit note` 不帶文字：印出現在寫的。`kit note --history`：這個資料夾最近的進度（包括已經關掉的 agent），重開或交接時先看。
- 給程式讀：`kit note --pid <pid> --json`（README「給程式讀的介面」）。
- Claude、Codex、omp 都可以；Codex 的沙箱可能不讓它寫 `~/.config/agentkit`。

## 0.5.3（2026-11-14）

更新後要做：`kit self-update`。

**你改過的 skill 不會被刪掉**
- 以前 `kit rm`、或 agent 不再要某個 skill 時，kit 直接刪掉那個資料夾，你改過的也一起刪。現在你改過的會留著，說一次「沒有刪」，之後 kit 不再管它，不要了自己刪。
- `kit sync --force` 蓋掉你改過的 skill 前，先把你那份搬到 `~/.config/agentkit/backups/skills/<名字>-<時間>/`（不在 skills 資料夾裡，agent 不會讀到），畫面會說備份在哪。
- 沒改過的照舊：直接更新、直接刪。

## 0.5.2（2026-11-13）

更新後要做：`kit self-update`、`kit sync`（放過 agent 的資料夾會重寫 Claude 的工具限制）。

**把 agent 放到資料夾（kit place）**
- 放好之後不再顯示「Claude 的設定沒有『只開這些工具』……」這行：放 agent 的人對它什麼都不能做。改成寫 agent 檔的人跑 `kit check`（`kit push` 也會跑）時看到一行提醒，不算問題。Codex、omp 真的不套用的限制照樣會說。
- Claude 的工具限制不再寫 `MultiEdit`：新的 Claude Code 沒有這個工具，每次開都會警告「Deny rule MultiEdit matches no tool」。有這個工具的舊版 Claude，擋 `Edit` 就會一起擋它。

## 0.5.1（2026-11-13）

更新後要做：`kit self-update`。

**context 細項：工具不再顯示成「?」**
- 有些公司的 gateway 會把 Claude 回來的 JSON 欄位照字母排（`"id"` 在 `"type"` 前面）。以前 kit 以為 `"type"` 一定排第一個，結果「工具（呼叫＋結果，依工具）」全部變成「?」、次數 0，「怎麼省」也說「?」。現在不管欄位怎麼排都認得出工具名稱。
- agent 動過的檔案清單（Read、Write、Edit）也一樣，以前在這種 gateway 下會漏掉或對錯檔案。

## 0.5.0（2026-11-13）

更新後要做：`kit self-update`、`kit sync`。

**貼上 MCP 設定**
- 新增 `kit new mcp [名字] --config <檔案|->`：把別人給的 MCP 設定（`{"mcpServers": …}` 這種 JSON、`claude mcp add …`、`codex mcp add …`、Codex 的 `config.toml`）存成檔案交給 kit，kit 寫成來源裡的 `mcp/<名字>.yaml`。設定裡有好幾個時，kit 列出名字請你選。
- `--look`：只看會寫成什麼，不寫（一行 JSON，給畫面程式用）。

**密碼、token 不進來源**
- 貼上時，像密碼或 token 的值（名字有 KEY、TOKEN、SECRET、PASSWORD、PASSPHRASE、AUTH 這些的，或有一段是 PASS、PWD、PW 的（`DB_PASS`、`MYSQL_PWD`）、`Authorization` header、`sk-`、`ghp_` 開頭的、網址裡的密碼……）自動換成 `${變數名}`，只告訴你變數名字，不印出值。
- `${變數名:-預設}` 的預設像密碼或 token 也算：貼上時換成 `${變數名}`，`kit check` 不讓過。
- server 名字是數字開頭的（`1password`），變數名字前面加 `MCP_`（`MCP_1PASSWORD_TOKEN`），不會是不能用的變數名字。
- `kit check`（所以 `kit push`）看到 mcp 的 yaml 裡直接寫著像密碼或 token 的值，就不讓過。
- 「很長的亂碼」要大小寫和數字混得很亂才算：`--workspace=AcmeCorpProduction2024` 這種英文字接起來的不算。kit 還是看錯時，在 yaml 最上層寫 `not_secret: ["args[3]"]`（列出那幾欄），`kit check` 就不管那幾欄（見 README 的「MCP」）。
- `kit sync` 時這台電腦沒設的變數會提醒一次。

**網址的 MCP**
- mcp 的 yaml 可以寫 `type: http`（或 `sse`）、`url`、`headers`。Claude Code、omp 照寫；Codex 寫成 `url`、`bearer_token_env_var`、`env_http_headers`、`http_headers`。Codex 不能用 SSE，這種的不放進 Codex（說一次）。
- Codex 不會代換 `${…}`：env 裡同名的 `${X}` 改用 `env_vars` 直接傳過去；其他照字面放並說一次。

**MCP 的套件**
- 貼上時把 `npx 套件`、`uvx 套件` 固定在現在最新的版本（只有這裡會連網查版本）。npm 寫了範圍或標籤的（`套件@^1`、`套件@next`）固定在符合它的最新版本，並提醒你原本寫什麼、固定在哪一版；確切的版本照寫的。
- 新增 `kit install-deps mcp <名字>`：把那個版本裝在 `~/.config/agentkit/mcp-deps/<名字>/`（跟 skill 的套件同樣的規則），之後每個工具直接跑裝好的那份，不用每次啟動時下載。沒裝的 `kit list` 會寫「每次啟動時下載」。
- `kit list` 的 `needs` 也列出 mcp 要的程式（node、uv、python、docker）。
- `kit new mcp <名字>`（不貼）產生的範本兩種寫法都有（跑程式、連網址）。

**這個帳號用哪一版：`kit status --json`**
- 新增 `kit status --json`：印 kit 的版本和 api、帳號名稱、時間、kit 本身和每個來源現在的 commit；用核准紀錄的帳號（例如 root）再加上核准紀錄的 serial、簽章對不對、每個的核准 commit。畫面程式（例如每台、每個帳號一格的面板）比 `commit` 和 `approved`，就知道是不是在用核准的那一版。欄位見 README 的「給程式讀的介面」。
- 只讀這台已經有的：不連網、什麼都不寫、不拿鎖。畫面程式不能直接問的帳號（root）可以自己跑 `kit status --json > <檔案>`，畫面程式讀那個檔案。
- Windows 版：一樣的指令、一樣的輸出，只是沒有核准紀錄：`approvals`、`approved` 一律是 `null`。

**一個資料夾就是一個 agent：`kit place`**
- 新增 `kit place <agent> <資料夾> [--tool claude|codex|omp] [--json]`：建好資料夾，放進 agent 的規則、skill、MCP（跟 `kit add --dir` 一樣），提示寫進資料夾的 `CLAUDE.md`／`AGENTS.md`，工具限制寫進資料夾的 `.claude/settings.local.json`。之後在那裡開的 `claude`、`codex`、`omp` 就是那個 agent；`kit add|rm --dir` 只改這個資料夾，`kit sync` 照 agent 檔更新。
- `kit sync` 照 agent 檔放它的規則、skill、MCP：agent 檔新加的放進來，拿掉的拿掉。`.agentkit` 只記你改過的：`種類:名字` 是你另外加的，`not:種類:名字` 是你用 `kit rm --dir` 拿掉的 agent 的（不會被放回來，再 `kit add --dir` 才回來）。
- agent 檔找不到或讀不懂（改了名字、來源不在、核准的版本沒有它）：資料夾照上次的樣子不動（提示、工具限制、MCP 都留著），說一次。
- 你自己已經有的 deny（帳號的 `settings.json`、資料夾的 `settings.local.json`）kit 不算成它的，之後也不會拿掉。
- 同一個 agent 再 place 一次只同步；別的 agent 的資料夾、或已經有別的東西的資料夾不動。Codex 不能只開某些工具、只能禁用 MCP 的工具，omp 在資料夾裡不能限制工具、只讀整個帳號的 MCP：做不到的會說。
- `kit list --json --dir` 的 `here.folder` 多了 `agent`（`kit place` 放的 agent 的名字，不是就 `null`）；這種資料夾的 `here.folder.items` 也列出 agent 的規則、skill、MCP（不含你拿掉的）。

**其他**
- `kit new` 失敗就是失敗：`--to` 找不到、檔案寫不進去時 exit 不是 0，`--look` 時 stdout 只有錯誤的 JSON（之前會再印一行，或說「已建立」）。
- Windows：`kit new mcp --config -` 用 UTF-8 讀標準輸入（Windows PowerShell 5.1 之前用主控台的字碼頁，中文會壞）；查 PyPI 前先開 TLS 1.2；名字只把 A-Z 變小寫（跟 Mac／Linux 一樣）。

**給程式讀的介面（1.3）**：`kit api` 印 `1.3`。新增 `kit status --json`、`kit new mcp … --config … --look`、`kit place … --json` 和錯誤 code `bad_config`、`several_servers`、`not_found`、`no_name`、`bad_name`、`exists`、`no_agent`、`no_parent`、`other_agent`、`not_empty`、`bad_dir`；`here.folder.agent`；`kit list --json` 的 mcp 多了 `type`、`vars`、`needs`、`packages`。要用的程式先確認 minor 至少是 3。

## 0.4.1（2026-11-13）

更新後要做：`kit self-update`。

**照訊息分組的檔案清單**
- `kit files --json` 多一個 `turns`：照你送出的每一則訊息分組（像 Claude Code 的 `/rewind`），每組有第幾則（`n`）、時間（`at`）、訊息的開頭（`text`，最多 30 個字）和那則訊息之後 agent 碰過的檔案。畫面程式可以列出「第 12 則 · 03:41 · 訊息開頭」，底下是那次動到的檔案。最新的在前，最多 30 則，每則最多 50 個檔案。Claude 的 sub-agent 碰的檔案照時間算進主對話的那一則；Codex、omp 也有。
- 這是 kit 第一次從紀錄裡拿出對話的字：只有每則訊息開頭最多 30 個字，其他的還是不拿。
- 沒有 `--json` 時印的清單沒變；`files` 也沒變。

**給程式讀的介面（1.2）**：`kit api` 印 `1.2`（`kit files` 新增 `turns`）。要用 `turns` 的程式先確認 minor 至少是 2。

## 0.4.0（2026-11-13）

更新後要做：`kit self-update`。

**agent 讀過、改過的檔案**
- 新增 `kit files --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--git] [--json]`：從 agent 自己的紀錄檔列出它讀過、改過、新寫的檔案（新的在前，同一個檔案只列一次，最多 200 個）。Claude 連它的 sub-agent 一起看；Codex 只看得到 patch 改的檔案；omp 看它的 read／edit／write。`--git` 再加上 `git status` 有變動的檔案。只拿路徑，不讀出對話或檔案內容。
- 給畫面程式用（例如在 agent 窗格上跳出清單、點一下用編輯器打開）：`--json` 印一行 JSON，欄位見 README 的「給程式讀的介面」。

**給程式讀的介面（1.1）**：`kit api` 印 `1.1`（新增 `kit files`）。要用 `kit files` 的程式先確認 minor 至少是 1。

## 0.3.0（2026-11-13）

更新後要做：`kit self-update`、`kit sync`。用 Herdr 的 kit 面板的話，Herdr 的面板改由你的 Herdr 設定提供（看那邊的說明）。

**Herdr 的面板搬出 kit**
- Herdr 的 kit 面板（Kit 清單、Agents、每個窗格的 Kit 按鈕和 context 那格）搬出 kit：Herdr 的面板改由你的 Herdr 設定提供（看那邊的說明）。kit 裡不再有 Herdr 的東西。
- `kit herdr-panel install|uninstall` 拿掉了。
- 升級（`kit self-update`、重跑安裝）時，已經裝在 Herdr 裡的舊面板 kit 不會去動：不更新、也不刪，怎麼換掉看你的 Herdr 設定說明。kit 自己安裝資料夾裡舊版留下的 `herdr/` 會刪掉。

**給程式讀的介面（1.0）**：README 的「給程式讀的介面」是唯一的清單（指令、欄位、錯誤 code）。
- 新增 `kit api`：印 `major.minor`（現在 `1.0`）。不相容的改變 major 加一，新增欄位或指令 minor 加一。
- 新增 `kit push --json`（可以加 `--dry-run`）：一行 JSON 寫會送（或送了）哪些檔案、沒送的檔案、commit 訊息、分支、PR 要合進哪裡、推到哪些 remote、PR 的網址。
- `kit list --json`：每個來源多 `changed`（`kit push` 會送的檔案），每個項目多 `changed`（`kit push` 會送它）。畫面程式不用再自己跑 git。
- `kit list --json`、`kit agents --json`、`kit push --json`、`kit collect --look`：stdout 只有 JSON，給人看的字都在 stderr；失敗時 stdout 是 `{"error": {"code": ..., "message": ...}}`（例如還沒 `kit init` 是 `not_init`）。
- `kit help` 列出 `kit collect ... --look` 和 `kit list --json --dir ... --pid ...`。

**其他**
- `json.awk`（和 `kit.ps1` 裡對應的部分）拿掉只給 Herdr 版面用的操作（`rmwhere`、`addnear`、`addbefore`、`swapwhere`、`rmholder`、`rowaround`、`unrow`）。
- Windows：`kit push` 判斷哪些檔案要送時分大小寫，跟 Mac／Linux 一樣（`Rules/x.md` 不算 rule）。
- 來源資料夾一律用解開捷徑後的路徑（symlink；Windows 也解開 junction 和 subst 的磁碟機）：`kit init` 存的，和 `kit push`、`kit check`、`kit new`、`kit update` 拿來比的，都是同一個。修好：在 Mac 上用經過捷徑的路徑（例如 `/tmp/...`，其實是 `/private/tmp/...`）`kit init` 的來源，`kit push`、`kit check` 會把它算成兩個、說名字重複。以前這樣 init 的不用重來，升級後就好；CLAUDE.md 裡引用規則的路徑也跟著改成解開後的（`kit sync` 自己會改）。

## 0.2.0（2026-11-12）

更新後要做：`kit self-update`、`kit sync`、Herdr 整個關掉重開。

**context：agent 的 context 用了多少、用在哪裡**
- `kit context --pid <pid> [--tool claude|codex|omp] [--dir 資料夾]`：印出用了多少（JSON）。Claude Code、Codex、omp 都可以。
- `kit context ... --detail`：像 Claude Code 的 `/context`，分類列出 token 用在哪裡（系統提示、工具、MCP、記憶檔、Skills、對話內容……）。Claude 的數字是問 Claude Code 自己的（不花錢、不叫模型、不跑 hook、不寫對話紀錄）；Codex、omp 用它們自己記的總數，各類是估的。
- `kit statusline`：`kit sync` 會在 Claude 底下的狀態列放「context 35%（139k / 400k）」。你已經有自己的 statusLine 時 kit 不動它。
- Herdr：每個 agent 窗格上方，Kit 按鈕右邊多一格 `context 35% 139k/400k`；按一下跳出細項視窗，可以看清單、拿掉 kit 管的 skill／規則／MCP、壓縮（`/compact`）、清空重來（`/clear`、`/new`）。（之後搬出 kit，見「下一版」。）

**skill 需要的程式和套件**
- `kit tools`、`kit install-tool <程式> [--min 版本]`：skill 要的 node、python、git 這台沒有或太舊時，告訴你，也可以一鍵安裝。
- `kit install-deps <skill> [npm|pip]`：skill 自己要的 npm 或 Python 套件，裝在 kit 自己的資料夾（Python 用 skill 自己的 venv），不跑套件的安裝程式。
- Herdr 的 Kit 清單：缺的程式或套件會出現「⚠ 需要…［安裝］」，先顯示要執行的指令，確定才裝。

**資料夾自己的規則、skill、MCP**
- `kit add/rm --dir <資料夾> ...`：只加到（或拿掉）那個資料夾的；在資料夾開的 agent 才會讀到。Herdr 的 Kit 清單在資料夾裡的 agent 上，只改那個資料夾。

**Claude 開啟時檢查有沒有在存對話紀錄**
- 從另一個 Claude 裡開的 Claude（例如用 Herdr 的 `hc` 開新分頁）會帶著 `CLAUDE_CODE_CHILD_SESSION=1`，這樣的 Claude **不存對話紀錄**，關掉後 `/resume` 找不回來。kit 在 Claude 開啟時檢查，遇到就跳警告。
- 正確開法：Mac、Linux `env -u CLAUDE_CODE_CHILD_SESSION CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1 claude`；Windows（PowerShell）`$env:CLAUDE_CODE_FORCE_SESSION_PERSISTENCE='1'; claude`。
- Windows 讀不到時不警告（例如 npm 裝的 Claude）。Codex、omp 不會這樣，不檢查。不想要：設 `KIT_TRANSCRIPT_CHECK=0`。

## 0.1.0（2026-11-11 以前）

第一版：`init`、`sync`、`list`、`add`、`rm`、`run`（Claude、Codex、omp）、`new`、`diff`、`update`、`check`、`push`、`collect`、`outdated`、`export-self`、`ci-template`、`self-update`、`uninstall`、簽名核准（`kit approve`），以及 Herdr 的 Kit 面板（`kit herdr-panel install`）。
