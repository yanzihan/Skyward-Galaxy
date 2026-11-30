## zh-Hans
- 修复：在恢复模式点「重启系统」或「关机」后手机会回到恢复模式（p3q 实测）。原因有两个：恢复模式发出的重启命令带一个空 reason，这台三星 bootloader 把它当成「重启到恢复模式」；另外按键进入恢复模式时 bootloader 会在 param 里留下 [BootChecker]RebootRecoveryWithKey 标记，系统成功启动前一直有效。现在「系统」和「关机」两个动作会先清空 BCB、清掉这个标记，再直接使用内核的普通重启/关机调用【p3q/b4q/y2q】

## zh-Hant
- 修復：在恢復模式點「重新啟動系統」或「關機」後手機會回到恢復模式（p3q 實測）。原因有兩個：恢復模式送出的重新啟動指令帶一個空 reason，這台三星 bootloader 把它當成「重新啟動到恢復模式」；另外按鍵進入恢復模式時 bootloader 會在 param 裡留下 [BootChecker]RebootRecoveryWithKey 標記，系統成功啟動前一直有效。現在「系統」和「關機」兩個動作會先清空 BCB、清掉這個標記，再直接使用核心的普通重新啟動/關機呼叫【p3q/b4q/y2q】

## en
- Fixed: choosing Restart > System or Power off in the recovery brought the phone back to the recovery (seen on the S21 Ultra). There were two reasons: the restart the recovery asks for carries an empty reason, which this Samsung bootloader takes for a boot to the recovery; and a recovery started with the keys leaves a [BootChecker]RebootRecoveryWithKey marker in param that the bootloader honours until a system start succeeds. Both actions now clear the bootloader message and that marker, then make the plain restart or power-off call the system's own reboot makes. [p3q/b4q/y2q]
