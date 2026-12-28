# SSH 和 RDP 的 VPN 路由

在 Linux 中可以同時保持多條 VPN 連線。下圖使用獨立測試網路。兩個 RDP 工作階段分別透過不同的 WireGuard 通道存取同一位址，SSH 則透過第三條通道連線。

![三個 VPN 工作階段](/images/optinel-multi.png)

## 建立 VPN

選取側邊欄的盾牌圖示，按一下 **New VPN**。輸入名稱並選擇類型。您可以手動填寫，也可以匯入單一對端的 WireGuard 設定檔或單一伺服器的 OpenVPN TLS 設定檔。請保留原始檔案。修改後需重新匯入。若已有相符的 NetworkManager 連線，在 **Profile source** 中選擇 **Link**。儲存後在 **VPNs** 中按一下 **Connect**，由 NetworkManager 處理登入。**Disconnect** 也會中斷其他應用程式使用的這條系統 VPN。

在 **Allowed networks** 中填寫目標網段，例如 `10.20.0.0/16`。VPN DNS 位址必須位於允許的網段內。可選擇連線時詢問或使用鑰匙圈。按一下 **Check fields** 檢查欄位，再按 **Save VPN** 儲存。

## 選擇網路路由

- **System routing** 使用目前的系統路由。升級時原有連線保留這項規則。
- **Ask every time** 每次開始工作階段時選擇 VPN。新增 SSH 和 RDP 連線預設使用這項規則。
- **Require VPN** 固定使用指定的 VPN。若 VPN 在應用程式中建立或連結，按一下 **Connect both** 先啟動 VPN 再連線到目標。Tailscale 和 ZeroTier 需在各自的用戶端中啟動。

VPN 中斷後，受影響的工作階段顯示 **Blocked**。其他 VPN 上的工作階段繼續運作。恢復後按一下 **Reconnect**。關閉工作階段後 VPN 仍會保持連線。

分頁會顯示目前的 VPN 名稱。空間不足時，非使用中的分頁只顯示盾牌圖示，將游標停在上方即可查看詳細資料。可以在 **Tabs** 中依 VPN 名稱搜尋。在 **Remote connections** 中，按一下 **End session** 旁的箭頭，即可前往對應的分頁或窗格。即使兩個工作階段使用相同主機和相同 VPN，也可以透過編號區分。

SSH 中斷後按 **Enter** 重新連線。複製分頁或分割窗格時會建立獨立的工作階段。**Ask every time** 允許重新選擇 VPN，**Require VPN** 會繼續要求原來的 VPN。如果已變更儲存的規則，請從連線清單重新開啟連線。

全螢幕 RDP 視窗的標題會顯示所選的 VPN，便於區分連到相同位址的工作階段。

重新啟動 Optinel 後，使用 VPN 的 SSH 和 RDP 分頁會保持離線。在 SSH 終端機中按 **Enter**，或在 RDP 分頁中按一下 **Reconnect**。Optinel 會先檢查 VPN 規則，再提示輸入 SSH 認證資料。使用 **Ask every time** 時可重新選擇 VPN，使用 **Require VPN** 時只能透過指定的 VPN 連線。取消後該分頁保持中斷，其他分頁不受影響。

不同 VPN 中的相同內網位址可能對應不同的伺服器。Optinel 會依 VPN 分別驗證 SSH 主機金鑰，請核對所選網路中伺服器的指紋。透過另一條 VPN 重新連線時，跟隨終端機的 SFTP 面板會清空原有檔案清單，再載入新伺服器的檔案。手動切換至獨立檔案伺服器的面板會保留自己的連線。

下圖中，兩個 RDP 工作階段連線至相同的位址和連接埠。**Via** 標示每個工作階段目前使用的 VPN。中斷 **Gateway South** 的 AnyConnect 通道後，只有透過該通道的工作階段遭到封鎖。**Client East** 的 WireGuard 工作階段仍保持連線。

![同一台遠端桌面分別透過 WireGuard 和 AnyConnect 連線](/images/optinel-mixed.png)

## 支援範圍

路由需要 NetworkManager、Python 3、PyGObject 和 iproute2。RDP 另需對應的擴充功能和 bubblewrap，使用 TCP 連線。使用主機名稱連線時，建議填入允許網段內的 VPN DNS 位址。

| 類型 | 連線方式 |
| --- | --- |
| WireGuard、OpenVPN | 在應用程式內建立或匯入，OpenVPN 需要對應的 NetworkManager 外掛程式。 |
| L2TP/IPsec | 使用 L2TP 外掛程式。分別提供帳戶密碼和 IPsec 預先共用金鑰。 |
| SSTP | 使用 SSTP 外掛程式。閘道使用私有 CA 時可選取 PEM 格式的 CA 憑證。 |
| IKEv2/IPsec | 可連結具獨立 XFRM 介面的系統連線。在應用程式內啟動需要 strongSwan 外掛程式及隔離路由設定。 |
| Fortinet SSL VPN、AnyConnect、GlobalProtect、Ivanti / Pulse、OpenConnect | 安裝 OpenConnect 用戶端和 NetworkManager 外掛程式。Fortinet 支援閘道連接埠和 Realm。 |
| Tailscale、ZeroTier | 先在對應用戶端加入網路。填入 Tailnet 名稱或 DNS 尾碼，或 16 位十六進位 ZeroTier 網路 ID。 |

OpenConnect 支援 **Ask when connecting**、**Keychain** 和 **Desktop sign-in**。需要多因素驗證或瀏覽器登入時，選擇桌面登入並使用相容的 NetworkManager 登入代理程式。實際支援情形取決於閘道。

在 Tailscale 或 ZeroTier 用戶端中連線後，按一下 **Refresh**。Optinel 會核對網路身分及通道介面。移除本機設定不會退出已加入的網路。外部用戶端的系統路由仍然有效。L2TP 和 SSTP 也可能為 PPP 對端本身新增一條主機路由。

**IKEv2 系統管理員設定會影響所有由 NetworkManager 管理的 strongSwan 連線。** Optinel 不會自動變更系統設定。請先閱讀[隔離路由說明](/en-US/guide/vpn#ikev2-routing)，再決定是否在專用環境中啟用。
