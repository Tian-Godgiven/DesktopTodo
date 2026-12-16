<script setup lang="ts">
import { ref } from "vue";
export interface TodoItem {
  id: string;
  text: string;
  completed: boolean;
  createdAt: number;
  dueAt?: number;
  notified?: boolean;
  completedAt?: number;
  archivedAt?: number;
}
defineProps<{
  todos: TodoItem[];
  now: number;
  timerLabel: (todo: TodoItem) => string;
}>();
const emit = defineEmits<{
  resize: [event: Event];
  toggle: [todo: TodoItem];
  openReminder: [todo: TodoItem];
  contextMenu: [event: MouseEvent, todo: TodoItem];
  dragStart: [todo: TodoItem];
  dragEnd: [];
  drop: [todoId: string];
}>();

const pointerDraggingId = ref<string | null>(null);
const lastDropTargetId = ref<string | null>(null);

function startPointerDrag(event: PointerEvent, todo: TodoItem) {
  if (todo.completed) return;
  event.preventDefault();
  pointerDraggingId.value = todo.id;
  lastDropTargetId.value = null;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  emit("dragStart", todo);
}

function movePointerDrag(event: PointerEvent) {
  if (!pointerDraggingId.value) return;
  const target = document
    .elementFromPoint(event.clientX, event.clientY)
    ?.closest<HTMLElement>("[data-todo-id]");
  const targetId = target?.dataset.todoId;
  if (
    targetId &&
    targetId !== pointerDraggingId.value &&
    targetId !== lastDropTargetId.value
  ) {
    lastDropTargetId.value = targetId;
    emit("drop", targetId);
  }
}

function endPointerDrag(event: PointerEvent) {
  if (!pointerDraggingId.value) return;
  (event.currentTarget as HTMLElement).releasePointerCapture(event.pointerId);
  pointerDraggingId.value = null;
  lastDropTargetId.value = null;
  emit("dragEnd");
}
</script>

<template>
  <ul :class="['todo-list', { 'is-pointer-dragging': pointerDraggingId }]" aria-label="待办列表">
    <li
      v-for="todo in todos"
      :key="todo.id"
      :class="[
        'todo',
        {
          completed: todo.completed,
          overdue: todo.dueAt && todo.dueAt <= now && !todo.completed,
        },
      ]"
      :data-todo-id="todo.id"
      @contextmenu.prevent="emit('contextMenu', $event, todo)"
    >
      <span
        :class="['drag-handle', { placeholder: todo.completed }]"
        :title="todo.completed ? undefined : '拖动排序'"
        @pointerdown="startPointerDrag($event, todo)"
        @pointermove="movePointerDrag"
        @pointerup="endPointerDrag"
        @pointercancel="endPointerDrag"
        >⠿</span
      ><textarea
        v-model="todo.text"
        class="todo-text"
        aria-label="待办内容"
        maxlength="300"
        rows="1"
        @input="emit('resize', $event)"
      />
      <time
        v-if="todo.completedAt"
        class="completed-at"
        :datetime="new Date(todo.completedAt).toISOString()"
        ><span>{{
          new Date(todo.completedAt).toLocaleDateString("zh-CN")
        }}</span
        ><span>{{
          new Date(todo.completedAt).toLocaleTimeString("zh-CN", {
            hour: "2-digit",
            minute: "2-digit",
            hour12: false,
          })
        }}</span></time
      ><button
        v-else
        class="timer"
        :title="todo.dueAt ? `倒计时：${timerLabel(todo)}` : '设置倒计时'"
        @click="emit('openReminder', todo)"
      >
        <span v-if="todo.dueAt">{{ timerLabel(todo) }}</span><svg
          v-else
          class="svg-icon time-icon"
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.75"
          aria-hidden="true"
        >
          <path d="M8 4v4l3 3m3.5-3a6.5 6.5 0 1 1-13 0a6.5 6.5 0 0 1 13 0Z" />
        </svg></button
      ><input
        :checked="todo.completed"
        class="check"
        type="checkbox"
        :aria-label="`完成：${todo.text}`"
        @change="emit('toggle', todo)"
      />
    </li>
  </ul>
</template>

<style lang="scss">
.todo-list {
  position: relative;
  display: grid;
  gap: 3px;
  max-height: calc(100vh - 132px);
  overflow: auto;
  margin: 0;
  padding: 0 10px;
  list-style: none;
  scrollbar-width: thin;
  scrollbar-color: #111 transparent;

  &::-webkit-scrollbar {
    width: 8px;
  }
  &::-webkit-scrollbar-track {
    background: transparent;
  }
  &::-webkit-scrollbar-thumb {
    border: 2px solid transparent;
    border-radius: 999px;
    background: #111;
    background-clip: padding-box;
    box-shadow: inset 0 0 0 1px #111;
  }
  &::-webkit-scrollbar-thumb:hover {
    background: #333;
  }

  &::after {
    position: sticky;
    z-index: 2;
    right: 0;
    bottom: 0;
    left: 0;
    height: 68px;
    margin-top: -28px;
    background: linear-gradient(transparent, rgba(255, 255, 255, 0.9));
    content: "";
    pointer-events: none;
  }

  &.is-pointer-dragging {
    cursor: grabbing;
    user-select: none;

    .drag-handle { cursor: grabbing; }
    .todo-text { pointer-events: none; }
  }
}
.todo {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  min-height: 39px;
  padding: 6px 5px;
  border: 1px solid transparent;
  border-radius: 9px;
  &:hover {
    border-color: #111;
    background: #f3f3f3;
  }
  &.completed .todo-text {
    color: #666;
    text-decoration: line-through;
  }
  &.overdue .timer {
    background: #111;
    color: #fff;
  }
}
.drag-handle {
  flex: none;
  width: 17px;
  margin-top: 5px;
  color: #555;
  font-size: 17px;
  line-height: 1;
  cursor: grab;
  touch-action: none;
  user-select: none;
  &.placeholder {
    visibility: hidden;
    cursor: default;
  }
}
.todo-text {
  flex: 1;
  width: 0;
  min-width: 0;
  min-height: 24px;
  resize: none;
  overflow: hidden;
  word-break: break-all;
  border: 0;
  outline: 0;
  background: transparent;
  color: inherit;
  font-size: var(--todo-font-size);
  line-height: 1.45;
}
.completed-at {
  display: grid;
  flex: none;
  margin-top: 2px;
  color: #555;
  font-size: 11px;
  line-height: 1.3;
  text-align: right;
  white-space: nowrap;
}
.timer {
  flex: none;
  min-width: 46px;
  height: 100%;
  border: 0;
  max-height: 27px;
  transform: translateY(-2px);
  border-radius: 7px;
  background: transparent;
  color: #111;
  font-size: 14px;
  white-space: nowrap;
  &:hover {
    background: #111;
    color: #fff;
  }
}
.check {
  appearance: none;
  flex: none;
  width: 18px;
  height: 18px;
  margin-top: 4px;
  border: 1px solid #111;
  border-radius: 4px;
  background: rgba(255, 255, 255, 0.7);
  cursor: pointer;
  &:checked {
    background-color: #111;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath d='M4 12.5 9.2 18 20 6' fill='none' stroke='%23fff' stroke-width='3.4' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E");
    background-size: 17px;
    background-position: center;
    background-repeat: no-repeat;
  }
}
.dark {
  .todo-list {
    scrollbar-color: #fff transparent;
    &::-webkit-scrollbar-thumb {
      background: #fff;
      box-shadow: inset 0 0 0 1px #fff;
    }
    &::-webkit-scrollbar-thumb:hover {
      background: #ddd;
    }
    &::after {
      background: linear-gradient(transparent, rgba(0, 0, 0, 0.9));
    }
  }
  .todo:hover {
    border-color: #303030;
    background: #252525;
  }
  .todo.completed .todo-text,
  .drag-handle,
  .completed-at {
    color: #aaa;
  }
  .todo.overdue .timer {
    background: #282828;
    color: #f0f0f0;
  }
  .timer {
    color: #edf1f5;
    &:hover {
      background: #fff;
      color: #111;
    }
  }
  .check {
    border-color: #fff;
    background: #000;
    &:checked {
      border-color: #fff;
      background-color: #fff;
      background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath d='M4 12.5 9.2 18 20 6' fill='none' stroke='%23111' stroke-width='3.4' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E");
    }
  }
}
</style>
