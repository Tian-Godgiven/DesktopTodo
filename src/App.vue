<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  disable as disableAutostart,
  enable as enableAutostart,
  isEnabled as isAutostartEnabled,
} from "@tauri-apps/plugin-autostart";
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import ReminderDialog from "./components/ReminderDialog.vue";
import SettingsMenu from "./components/SettingsMenu.vue";
import TodoList from "./components/TodoList.vue";

type Theme = "light" | "dark";
interface Todo {
  id: string;
  text: string;
  completed: boolean;
  createdAt: number;
  dueAt?: number;
  notified?: boolean;
  completedAt?: number;
  archivedAt?: number;
}
interface SavedState {
  theme: Theme;
  fontSize: number;
  todos: Todo[];
  archivedTodos: Todo[];
}

const legacyStorageKey = "desktop-todo.state.v1";
const defaultState: SavedState = {
  theme: "light",
  fontSize: 16,
  todos: [
    {
      id: crypto.randomUUID(),
      text: "欢迎使用 DesktopTodo",
      completed: false,
      createdAt: Date.now(),
    },
    {
      id: crypto.randomUUID(),
      text: "点击任务即可编辑内容",
      completed: false,
      createdAt: Date.now(),
    },
  ],
  archivedTodos: [],
};
function readLegacyState(): SavedState | null {
  try {
    const saved = localStorage.getItem(legacyStorageKey);
    return saved ? { ...defaultState, ...JSON.parse(saved) } : null;
  } catch {
    return null;
  }
}
const todos = ref<Todo[]>(defaultState.todos);
const archivedTodos = ref<Todo[]>(defaultState.archivedTodos);
const theme = ref<Theme>(defaultState.theme);
const fontSize = ref(defaultState.fontSize);
const draft = ref("");
const now = ref(Date.now());
const draggingId = ref<string | null>(null);
const contextMenu = ref<{ todoId: string; x: number; y: number } | null>(null);
const hydrated = ref(false);
const reminderTodoId = ref<string | null>(null);
const settingsOpen = ref(false);
const autostartEnabled = ref(false);
const canConfigureAutostart = !import.meta.env.DEV;
const activeCount = computed(
  () => todos.value.filter((todo) => !todo.completed).length,
);
const completedCount = computed(() => todos.value.length - activeCount.value);
// The persisted array is also the visual order. Completed tasks are inserted at
// the boundary below active tasks; unchecking deliberately leaves them in place.
const visibleTodos = computed(() => todos.value);

async function persist() {
  if (!hydrated.value) return;
  await invoke("save_app_state", {
    state: {
      theme: theme.value,
      fontSize: fontSize.value,
      todos: todos.value,
      archivedTodos: archivedTodos.value,
    },
  });
}
async function hydrate() {
  const saved = await invoke<SavedState | null>("load_app_state");
  const state = saved ?? readLegacyState();
  if (state) {
    todos.value = state.todos;
    archivedTodos.value = state.archivedTodos ?? [];
    theme.value = state.theme;
    fontSize.value = state.fontSize;
  }
  hydrated.value = true;
  if (!saved && state) {
    await persist();
    localStorage.removeItem(legacyStorageKey);
  }
}
function addTodo() {
  const text = draft.value.trim();
  if (!text) return;
  todos.value.unshift({
    id: crypto.randomUUID(),
    text,
    completed: false,
    createdAt: Date.now(),
  });
  draft.value = "";
}
function autoResize(event: Event) {
  const input = event.target as HTMLTextAreaElement;
  input.style.height = "auto";
  input.style.height = `${input.scrollHeight}px`;
}
function removeTodo(id: string) {
  todos.value = todos.value.filter((todo) => todo.id !== id);
}
function archiveCompleted() {
  const archivedAt = Date.now();
  const completed = todos.value
    .filter((todo) => todo.completed)
    .map((todo) => ({ ...todo, archivedAt }));
  archivedTodos.value.push(...completed);
  todos.value = todos.value.filter((todo) => !todo.completed);
}
function toggleCompleted(todo: Todo) {
  todo.completed = !todo.completed;
  todo.completedAt = todo.completed ? Date.now() : undefined;
  if (!todo.completed) return;

  todo.dueAt = undefined;
  todo.notified = false;
  const currentIndex = todos.value.indexOf(todo);
  todos.value.splice(currentIndex, 1);
  const firstCompletedIndex = todos.value.findIndex((item) => item.completed);
  const insertIndex =
    firstCompletedIndex < 0 ? todos.value.length : firstCompletedIndex;
  todos.value.splice(insertIndex, 0, todo);
}
function openContextMenu(event: MouseEvent, todo: Todo) {
  contextMenu.value = { todoId: todo.id, x: event.clientX, y: event.clientY };
}
function deleteContextTodo() {
  if (contextMenu.value) removeTodo(contextMenu.value.todoId);
  contextMenu.value = null;
}
function openTimer(todo: Todo) {
  if (todo.completed) return;
  reminderTodoId.value = todo.id;
}
function closeTimer() {
  reminderTodoId.value = null;
}
function updateReminder(dueAt: number) {
  const todo = todos.value.find((item) => item.id === reminderTodoId.value);
  if (todo) {
    todo.dueAt = dueAt;
    todo.notified = false;
  }
  closeTimer();
}
function clearReminder() {
  const todo = todos.value.find((item) => item.id === reminderTodoId.value);
  if (todo) {
    todo.dueAt = undefined;
    todo.notified = false;
  }
  closeTimer();
}
function timerLabel(todo: Todo) {
  if (todo.completed || !todo.dueAt) return "";
  const remaining = todo.dueAt - now.value;
  if (remaining <= 0) return "已到期";
  const seconds = Math.ceil(remaining / 1000);
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  return hours > 0
    ? `${hours}:${String(minutes).padStart(2, "0")}:${String(seconds % 60).padStart(2, "0")}`
    : `${minutes}:${String(seconds % 60).padStart(2, "0")}`;
}
async function notifyDueTasks() {
  for (const todo of todos.value) {
    if (
      !todo.completed &&
      todo.dueAt &&
      todo.dueAt <= now.value &&
      !todo.notified
    ) {
      todo.notified = true;
      try {
        await Promise.all([
          sendNotification({ title: "任务期限已到", body: todo.text }),
          invoke("play_notification_sound"),
        ]);
      } catch (error) {
        console.error("无法发送提醒通知", error);
      }
    }
  }
}
async function requestNotifications() {
  if (!(await isPermissionGranted())) await requestPermission();
}
function toggleTheme() {
  theme.value = theme.value === "light" ? "dark" : "light";
}
async function toggleAutostart() {
  if (!canConfigureAutostart) return;
  try {
    if (autostartEnabled.value) await disableAutostart();
    else await enableAutostart();
    autostartEnabled.value = !autostartEnabled.value;
  } catch (error) {
    console.error("无法更新开机自启动设置", error);
  }
}
function closeApp() {
  void invoke("hide_main_window");
}
function closeTransientMenus(event: MouseEvent) {
  const target = event.target as HTMLElement;
  if (!target.closest(".settings-menu") && !target.closest(".settings-button"))
    settingsOpen.value = false;
}
function startDrag(event: MouseEvent) {
  if ((event.target as HTMLElement).closest("button")) return;
  void getCurrentWindow().startDragging();
}
function dragStart(event: DragEvent, todo: Todo) {
  if (!todo.completed) draggingId.value = todo.id;
  event.dataTransfer?.setData("text/plain", todo.id);
  if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
}
function dragOver(event: DragEvent) {
  if (event.dataTransfer) event.dataTransfer.dropEffect = "move";
}
function dragEnd() {
  draggingId.value = null;
}
function dropOn(targetId: string) {
  const sourceId = draggingId.value;
  draggingId.value = null;
  if (!sourceId || sourceId === targetId) return;
  const sourceIndex = todos.value.findIndex((todo) => todo.id === sourceId);
  const targetIndex = todos.value.findIndex((todo) => todo.id === targetId);
  if (sourceIndex < 0 || targetIndex < 0) return;
  const [source] = todos.value.splice(sourceIndex, 1);
  todos.value.splice(targetIndex, 0, source);
}
let ticker: number | undefined;
let persistTimer: number | undefined;
onMounted(async () => {
  try {
    await hydrate();
  } catch (error) {
    console.error("无法读取 DesktopTodo 数据", error);
    hydrated.value = true;
  }
  if (canConfigureAutostart) {
    try {
      autostartEnabled.value = await isAutostartEnabled();
    } catch (error) {
      console.error("无法读取开机自启动状态", error);
    }
  }
  requestNotifications();
  ticker = window.setInterval(() => {
    now.value = Date.now();
    void notifyDueTasks();
  }, 1000);
  window.addEventListener("mousedown", closeTransientMenus);
});
onBeforeUnmount(() => {
  window.clearInterval(ticker);
  window.clearTimeout(persistTimer);
  window.removeEventListener("mousedown", closeTransientMenus);
});
watch(
  [todos, archivedTodos, theme, fontSize],
  () => {
    if (!hydrated.value) return;
    window.clearTimeout(persistTimer);
    persistTimer = window.setTimeout(() => {
      void persist().catch((error) =>
        console.error("无法保存 DesktopTodo 数据", error),
      );
    }, 250);
  },
  { deep: true },
);
</script>

<template>
  <main
    :class="['app', theme]"
    :style="{ '--todo-font-size': `${fontSize}px` }"
  >
    <div class="panel">
      <header
        class="titlebar"
        title="拖动此处可移动窗口"
        @mousedown.left="startDrag"
      >
        <div class="brand"><span>DesktopTodo</span></div>
        <div class="toolbar">
          <button
            class="icon-button settings-button"
            title="设置"
            @click="settingsOpen = !settingsOpen"
          >
            <svg
              class="svg-icon"
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              aria-hidden="true"
            >
              <path
                d="m13.258 8.354l.904.805a.91.91 0 0 1 .196 1.169l-1.09 1.862a.94.94 0 0 1-.35.341a1 1 0 0 1-.478.125a1 1 0 0 1-.306-.046l-1.157-.382q-.304.195-.632.349l-.243 1.173a.93.93 0 0 1-.339.544a.97.97 0 0 1-.618.206H6.888a.97.97 0 0 1-.618-.206a.93.93 0 0 1-.338-.544l-.244-1.173a6 6 0 0 1-.627-.35L3.9 12.61a1 1 0 0 1-.306.046a1 1 0 0 1-.477-.125a.94.94 0 0 1-.35-.34l-1.129-1.863a.91.91 0 0 1 .196-1.187L2.737 8v-.354l-.904-.805a.91.91 0 0 1-.196-1.169L2.766 3.81a.94.94 0 0 1 .35-.341a1 1 0 0 1 .477-.125a1 1 0 0 1 .306.028l1.138.4q.305-.195.632-.349l.244-1.173a.93.93 0 0 1 .338-.544a.97.97 0 0 1 .618-.206h2.238a.97.97 0 0 1 .618.206c.175.137.295.33.338.544l.244 1.173q.325.155.627.35l1.162-.382a.98.98 0 0 1 .784.078c.145.082.265.2.35.34l1.128 1.863a.91.91 0 0 1-.182 1.187l-.918.782z"
              />
              <path d="M10.5 8a2.5 2.5 0 1 1-5 0a2.5 2.5 0 0 1 5 0Z" />
            </svg>
          </button>
          <button
            class="icon-button close-button"
            title="隐藏到系统托盘"
            aria-label="隐藏到系统托盘"
            @click="closeApp"
          >
            ×
          </button>
        </div>
        <SettingsMenu
          v-if="settingsOpen"
          :theme="theme"
          :font-size="fontSize"
          :autostart-enabled="autostartEnabled"
          :can-configure-autostart="canConfigureAutostart"
          @toggle-theme="toggleTheme"
          @decrease-font="fontSize -= 1"
          @increase-font="fontSize += 1"
          @toggle-autostart="toggleAutostart"
        />
      </header>
      <form class="add-form" @submit.prevent="addTodo">
        <textarea
          v-model="draft"
          aria-label="新待办"
          placeholder="添加一项待办…"
          maxlength="300"
          rows="1"
          @input="autoResize"
        ></textarea
        ><button type="submit" class="add-button" :disabled="!draft.trim()">
          添加</button
        ><button
          type="button"
          class="archive-button"
          :disabled="!completedCount"
          @click="archiveCompleted"
        >
          归档
        </button>
      </form>
      <TodoList
        :todos="visibleTodos"
        :now="now"
        :timer-label="timerLabel"
        @resize="autoResize"
        @toggle="toggleCompleted"
        @open-reminder="openTimer"
        @context-menu="openContextMenu"
        @drag-start="dragStart"
        @drag-end="dragEnd"
        @drag-over="dragOver"
        @drop="dropOn"
      />
    </div>
    <div
      v-if="contextMenu"
      class="context-menu"
      :style="{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }"
    >
      <button @click="deleteContextTodo">删除任务</button>
    </div>
    <ReminderDialog
      v-if="reminderTodoId"
      :due-at="todos.find((todo) => todo.id === reminderTodoId)?.dueAt"
      @close="closeTimer"
      @save="updateReminder"
      @clear="clearReminder"
    />
  </main>
</template>

<style lang="scss">
@use "./styles/tokens" as tokens;

/* Base */
:root {
  font-family:
    "Sarasa Mono SC", "Cascadia Mono", "Microsoft YaHei", ui-monospace,
    monospace;
  color: tokens.$light-ink;
  background: transparent;
  font-synthesis: none;
}
* {
  box-sizing: border-box;
}
body {
  min-width: 320px;
  min-height: 100vh;
  margin: 0;
}
button,
input,
textarea {
  font: inherit;
}
button {
  cursor: pointer;
  &:disabled {
    cursor: default;
    opacity: 0.42;
  }
}

/* Main window */
.app {
  min-height: 100vh;
  background: transparent;

  .panel {
    min-height: 100vh;
    overflow: hidden;
    border: 1px solid tokens.$light-chrome-border;
    border-radius: tokens.$radius-panel;
    background: tokens.$light-surface;
  }
  .titlebar {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 48px;
    padding: 0 12px 0 16px;
    border-bottom: 1px solid tokens.$light-chrome-border;
    user-select: none;
  }
  .brand {
    font-size: 14px;
    font-weight: 720;
    letter-spacing: 0.15px;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 3px;
  }
  .icon-button {
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: tokens.$light-ink;
  }
  .icon-button {
    width: 34px;
    height: 34px;
    font-size: 18px;
  }
  .close-button {
    font-size: 19px;
    line-height: 1;
  }
  .icon-button:hover {
    background: tokens.$light-ink;
    color: #fff;
  }
  .close-button:hover {
    background: #e95040;
    color: #fff;
  }

  /* Add task */
  .add-form {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 14px 12px;
    textarea {
      flex: 1;
      min-width: 0;
      resize: none;
      overflow: hidden;
      border: 1px solid tokens.$light-chrome-border;
      border-radius: tokens.$radius-control;
      padding: 9px 11px;
      outline: 0;
      background: #fff;
      color: inherit;
      font-size: 13px;
      line-height: 1.4;
      &:focus {
        outline: 2px solid tokens.$light-ink;
        outline-offset: 1px;
      }
    }
  }
  .add-button,
  .archive-button {
    flex: none;
    align-self: flex-start;
    height: 36px;
    border: 1px solid tokens.$light-chrome-border;
    border-radius: tokens.$radius-control;
    padding: 0 13px;
    background: transparent;
    color: tokens.$light-ink;
    font-size: 13px;
    font-weight: 650;
    &:not(:disabled):hover {
      background: tokens.$light-ink;
      color: #fff;
    }
  }

  /* Settings and context menu */
  .context-menu {
    position: absolute;
    z-index: 15;
    border: 1px solid tokens.$light-chrome-border;
    border-radius: tokens.$radius-control;
    background: #fff;
    box-shadow: none;
  }
  .context-menu {
    position: fixed;
    min-width: 96px;
    overflow: hidden;
    button {
      width: 100%;
      border: 0;
      padding: 8px 11px;
      background: transparent;
      color: inherit;
      text-align: left;
      font-size: 12px;
      &:hover {
        background: tokens.$light-ink;
        color: #fff;
      }
    }
  }

  /* Dark theme */
  &.dark {
    color: tokens.$dark-ink;
    .panel {
      border-color: tokens.$dark-chrome-border;
      background: tokens.$dark-surface;
    }
    .titlebar {
      border-color: tokens.$dark-chrome-border;
    }
    .brand,
    .icon-button {
      color: tokens.$dark-ink;
    }
    .icon-button:hover {
      background: tokens.$dark-hover;
      color: #fff;
    }
    .add-form textarea {
      border-color: tokens.$dark-chrome-border;
      background: rgba(8, 8, 8, 0.55);
      color: tokens.$dark-ink;
    }
    .add-button,
    .archive-button {
      border-color: #f2f2f2;
      background: #f2f2f2;
      color: #111;
    }
    .context-menu {
      border-color: tokens.$dark-chrome-border;
      background: #171717;
    }
  }
}

.svg-icon {
  display: inline-block;
  width: 16px;
  height: 16px;
  fill: currentColor;
  vertical-align: middle;
}
.settings-button .svg-icon,
.timer .time-icon {
  fill: none;
}

@media (max-width: 430px) {
  .app {
    padding: 5px;
    .panel {
      min-height: calc(100vh - 10px);
      border-radius: 12px;
    }
  }
}
</style>
