<script setup lang="ts">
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
  drop: [todoId: string];
}>();
</script>

<template>
  <ul class="todo-list" aria-label="待办列表">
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
      :draggable="!todo.completed"
      @dragstart="emit('dragStart', todo)"
      @dragover.prevent="!todo.completed"
      @drop="!todo.completed && emit('drop', todo.id)"
      @contextmenu.prevent="emit('contextMenu', $event, todo)"
    >
      <span
        :class="['drag-handle', { placeholder: todo.completed }]"
        :title="todo.completed ? undefined : '拖动排序'"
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
        >{{
          new Date(todo.completedAt).toLocaleString("zh-CN", { hour12: false })
        }}</time><button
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
  display: grid;
  gap: 3px;
  max-height: calc(100vh - 174px);
  overflow: auto;
  margin: 0;
  padding: 0 10px;
  list-style: none;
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
  border: 0;
  outline: 0;
  background: transparent;
  color: inherit;
  font-size: var(--todo-font-size);
  line-height: 1.45;
}
.completed-at {
  flex: none;
  margin-top: 4px;
  color: #555;
  font-size: 11px;
  line-height: 18px;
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
