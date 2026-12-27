# SSH 和 RDP 的 VPN 路由

在 Linux 中可以同時保持多條 VPN 連線。下圖使用獨立測試網路。兩個 RDP 工作階段分別透過不同的 WireGuard 通道存取同一位址，SSH 則透過第三條通道連線。

![三個 VPN 工作階段](/images/optinel-multi.png)

## 建立 VPN

選取側邊欄的盾牌圖示，按一下 **New VPN**。輸入名稱並選擇類型。您可以手動填寫，也可以匯入單一對端的 WireGuard 設定檔或單一伺服器的 OpenVPN TLS 設定檔。請保留原始檔案。修改後需重新匯入。若已有相符的 NetworkManager 連線，在 **Profile source** 中選擇 **Link** 並在系統設定中啟停。

在 **Allowed networks** 中填寫目標網段，例如 `10.20.0.0/16`。VPN DNS 位址必須位於允許的網段內。可選擇連線時詢問或使用鑰匙圈。按一下 **Check fields** 檢查欄位，再按 **Save VPN** 儲存。

## 選擇網路路由

- **System routing** 使用目前的系統路由。升級時原有連線保留這項規則。
- **Ask every time** 每次開始工作階段時選擇 VPN。新增 SSH 和 RDP 連線預設使用這項規則。
- **Require VPN** 固定使用指定的 VPN。若該 VPN 離線，按一下 **Connect both** 先啟動 VPN 再連線到目標。

VPN 中斷後，受影響的工作階段顯示 **Blocked**。其他 VPN 上的工作階段繼續運作。恢復後按一下 **Reconnect**。關閉工作階段後 VPN 仍會保持連線。

## 支援範圍

路由需要 NetworkManager、Python 3、PyGObject 和 iproute2。RDP 另需對應的擴充功能和 bubblewrap，使用 TCP 連線。WireGuard、OpenVPN 和 L2TP/IPsec 可在應用程式內定義並啟動，需有對應的系統支援。AnyConnect、GlobalProtect、Ivanti / Pulse 和 OpenConnect 需要相容的外掛程式和登入代理程式。IKEv2/IPsec、SSTP 和 Fortinet 需連結已啟動且可驗證的系統通道。Tailscale 和 ZeroTier 目前僅支援儲存設定。
