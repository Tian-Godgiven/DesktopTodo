# DesktopTodo

一个安静地停留在 Windows 桌面上的本地待办工具。

## 功能

- 非置顶桌面待办窗口，支持拖动与调整大小
- 新建、编辑、拖拽排序、完成、右键删除与归档任务
- 倒计时或今天指定时间提醒，使用 Windows 原生通知与提示音
- 本地数据持久化、自动备份与窗口位置恢复
- 深色 / 浅色主题、字体大小、开机自启动设置

## 开发

```powershell
npm install
npm run tauri dev
```

## 构建

```powershell
npm run tauri build
```

Windows 安装包将生成在 `src-tauri/target/release/bundle/`。
