# 安裝 kit

先把公司的 agentkit repo clone 下來（網址問管理這個 repo 的人），再照你的系統做。
第一次用（特別是 Windows）：照 docs/company.md 從頭做一次，從安裝到第一次送出修改都有。

kit 本體是一個執行檔 kit-rs（原始碼在 `rs/`）。公司不用別人編好的：每台都從這份原始碼自己編，編好複製到 kit 的資料夾，再跑安裝。
要先裝 Rust（`rustup`，Windows 還要它的 C++ 編譯工具），跟從原始碼編 Herdr 是同一套；編的時候 cargo 會從 crates.io 抓套件的原始碼。
一定用 clone 現在的版本編、編完馬上裝，中間不要 `git pull`：kit 只跑跟自己同一個 commit 編的 kit-rs。裝和更新都是同一段。

## Windows

照 docs/company.md 第 1 節，在 clone 的資料夾裡把那一段整段貼上（先 `cargo build`，把 kit-rs.exe 複製到 kit 的資料夾，最後一行是）：

    powershell -NoProfile -ExecutionPolicy Bypass -File windows\install.ps1

不用管理員權限。開新的終端機後，在 cmd 和 PowerShell 都能打 `kit`。

## Linux / Mac

需要 bash、awk、git 和 Rust。Mac 還沒有 git 的話，先打 `xcode-select --install`。
在 clone 的資料夾裡打：

    cd rs && cargo build --release --locked
    d=${AGENTKIT_HOME:-$HOME/.local/share/agentkit}; mkdir -p "$d"
    cp target/release/kit-rs "$d/kit-rs.new" && mv -f "$d/kit-rs.new" "$d/kit-rs" && : > "$d/kit-rs.build"
    cd .. && sh unix/install.sh

開新的終端機後就能打 `kit`。安裝時印「kit-rs 用這裡已有的這一版（例如自己編的）」是對的：用的就是剛剛編的那支。

## 裝好以後

    kit init <團隊來源的網址>
    kit help

每個指令的用法看 README.md，各版改了什麼看 docs/changes.md。
更新：`kit self-update`，再 `kit sync`。它拿公司 repo 的新版、用 cargo 從原始碼編那一版的 kit-rs 再換上（`kit-rs.build` 是上面那段寫的，告訴 kit 這台自己編）；編不起來 kit 維持原本的版本。kit 壞到不能用時：`git pull`，上面這段再做一次，再 `kit sync`。
