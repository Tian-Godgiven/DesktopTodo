<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref } from "vue";

const props = defineProps<{
  dueAt?: number;
}>();

const emit = defineEmits<{
  close: [];
  save: [dueAt: number];
  clear: [];
}>();

type PickerKind = "hour" | "minute";

const reminderKind = ref<"minutes" | "time">("minutes");
const minutes = ref(
  props.dueAt
    ? String(Math.max(1, Math.ceil((props.dueAt - Date.now()) / 60_000)))
    : "25",
);
const selectedTime = props.dueAt ? new Date(props.dueAt) : new Date();
const hour = ref(selectedTime.getHours());
const minute = ref(selectedTime.getMinutes());
const error = ref("");
const timePickerOpen = ref(false);
const hourPicker = ref<HTMLElement | null>(null);
const minutePicker = ref<HTMLElement | null>(null);
const pickerDrag = ref<{
  kind: PickerKind;
  startY: number;
  startScrollTop: number;
} | null>(null);
const hours = Array.from({ length: 24 }, (_, value) => value);
// Repeat the minute range so scrolling can pass from 59 to 00 in either direction.
const minuteValues = Array.from({ length: 180 }, (_, index) => index % 60);
const minuteCycleOffset = 60;
const pickerOptionHeight = 42;
let pickerAnimationFrame: number | undefined;

const formattedTime = computed(
  () =>
    `${String(hour.value).padStart(2, "0")}:${String(minute.value).padStart(2, "0")}`,
);

function pickerElement(kind: PickerKind) {
  return kind === "hour" ? hourPicker.value : minutePicker.value;
}

function pickerValue(kind: PickerKind) {
  return kind === "hour" ? hour.value : minute.value;
}

function centerPickerValue(
  kind: PickerKind,
  value: number,
  behavior: ScrollBehavior,
) {
  const selector =
    kind === "minute"
      ? `[data-cycle-index="${minuteCycleOffset + value}"]`
      : `[data-time-value="${value}"]`;
  pickerElement(kind)
    ?.querySelector<HTMLElement>(selector)
    ?.scrollIntoView({ block: "center", behavior });
}

function setPickerValue(
  kind: PickerKind,
  value: number,
  behavior: ScrollBehavior = "smooth",
) {
  if (kind === "hour") hour.value = value;
  else minute.value = value;
  centerPickerValue(kind, value, behavior);
}

function syncPickerValue(kind: PickerKind) {
  const picker = pickerElement(kind);
  if (!picker) return;
  const center = picker.getBoundingClientRect().top + picker.clientHeight / 2;
  const nearest = Array.from(
    picker.querySelectorAll<HTMLElement>("[data-time-value]"),
  ).reduce<HTMLElement | null>((closest, option) => {
    if (!closest) return option;
    const distance = Math.abs(
      option.getBoundingClientRect().top + option.offsetHeight / 2 - center,
    );
    const closestDistance = Math.abs(
      closest.getBoundingClientRect().top + closest.offsetHeight / 2 - center,
    );
    return distance < closestDistance ? option : closest;
  }, null);
  if (!nearest) return;
  if (kind === "hour") hour.value = Number(nearest.dataset.timeValue);
  else minute.value = Number(nearest.dataset.timeValue) % 60;
}

function queuePickerSync(kind: PickerKind) {
  if (pickerAnimationFrame !== undefined)
    window.cancelAnimationFrame(pickerAnimationFrame);
  pickerAnimationFrame = window.requestAnimationFrame(() => {
    syncPickerValue(kind);
    rebalanceMinuteWheel();
  });
}

function rebalanceMinuteWheel() {
  const picker = minutePicker.value;
  if (!picker) return;
  const cycleHeight = pickerOptionHeight * 60;
  if (picker.scrollTop < cycleHeight / 2) picker.scrollTop += cycleHeight;
  if (picker.scrollTop > cycleHeight * 1.5) picker.scrollTop -= cycleHeight;
}

function startPickerDrag(event: PointerEvent, kind: PickerKind) {
  const picker = pickerElement(kind);
  if (!picker) return;
  picker.setPointerCapture(event.pointerId);
  pickerDrag.value = {
    kind,
    startY: event.clientY,
    startScrollTop: picker.scrollTop,
  };
}

function dragPicker(event: PointerEvent, kind: PickerKind) {
  const drag = pickerDrag.value;
  const picker = pickerElement(kind);
  if (!drag || drag.kind !== kind || !picker) return;
  picker.scrollTop = drag.startScrollTop - (event.clientY - drag.startY);
}

function stopPickerDrag(event: PointerEvent, kind: PickerKind) {
  if (pickerDrag.value?.kind !== kind) return;
  pickerElement(kind)?.releasePointerCapture(event.pointerId);
  pickerDrag.value = null;
  syncPickerValue(kind);
  centerPickerValue(kind, pickerValue(kind), "smooth");
}

async function openTimePicker() {
  reminderKind.value = "time";
  timePickerOpen.value = !timePickerOpen.value;
  if (!timePickerOpen.value) return;
  await nextTick();
  centerPickerValue("hour", hour.value, "auto");
  centerPickerValue("minute", minute.value, "auto");
}

function closeTimePickerOnOutside(event: MouseEvent) {
  if (!(event.target as HTMLElement).closest(".time-field"))
    timePickerOpen.value = false;
}

function saveReminder() {
  error.value = "";
  if (reminderKind.value === "minutes") {
    const value = Number(minutes.value);
    if (!Number.isFinite(value) || value <= 0) {
      error.value = "请输入大于 0 的分钟数。";
      return;
    }
    emit("save", Date.now() + Math.round(value * 60_000));
    return;
  }

  const due = new Date();
  due.setHours(hour.value, minute.value, 0, 0);
  if (due.getTime() <= Date.now()) {
    error.value = "请选择今天稍后的时间。";
    return;
  }
  emit("save", due.getTime());
}

onBeforeUnmount(() => {
  if (pickerAnimationFrame !== undefined)
    window.cancelAnimationFrame(pickerAnimationFrame);
});
</script>

<template>
  <div class="modal-backdrop" @mousedown.self="emit('close')">
    <section
      class="timer-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="timer-title"
      @mousedown="closeTimePickerOnOutside"
    >
      <header>
        <h2 id="timer-title">设置提醒</h2>
        <button class="dialog-close" title="关闭" @click="emit('close')">
          ×
        </button>
      </header>

      <div class="timer-option">
        <label for="timer-minutes">倒计时</label>
        <div>
          <input
            id="timer-minutes"
            v-model="minutes"
            min="1"
            step="1"
            type="number"
            @input="reminderKind = 'minutes'"
          />
          <span>分钟后</span>
        </div>
      </div>

      <div class="timer-option time-option">
        <label>今天时间</label>
        <div class="time-field">
          <button class="choose-time" @click="openTimePicker">
            {{ formattedTime }}
          </button>
          <div v-if="timePickerOpen" class="time-popover" @mousedown.stop>
            <div class="popover-wheels">
              <div
                ref="hourPicker"
                :class="[
                  'popover-values',
                  { 'is-dragging': pickerDrag?.kind === 'hour' },
                ]"
                @pointerdown="startPickerDrag($event, 'hour')"
                @pointermove="dragPicker($event, 'hour')"
                @pointerup="stopPickerDrag($event, 'hour')"
                @pointercancel="stopPickerDrag($event, 'hour')"
                @scroll="queuePickerSync('hour')"
              >
                <button
                  v-for="value in hours"
                  :key="value"
                  :class="{ selected: hour === value }"
                  :data-time-value="value"
                  @click="setPickerValue('hour', value)"
                >
                  {{ String(value).padStart(2, "0") }}
                </button>
              </div>
              <span>:</span>
              <div
                ref="minutePicker"
                :class="[
                  'popover-values',
                  { 'is-dragging': pickerDrag?.kind === 'minute' },
                ]"
                @pointerdown="startPickerDrag($event, 'minute')"
                @pointermove="dragPicker($event, 'minute')"
                @pointerup="stopPickerDrag($event, 'minute')"
                @pointercancel="stopPickerDrag($event, 'minute')"
                @scroll="queuePickerSync('minute')"
              >
                <button
                  v-for="(value, index) in minuteValues"
                  :key="index"
                  :class="{ selected: minute === value }"
                  :data-time-value="value"
                  :data-cycle-index="index"
                  @click="setPickerValue('minute', value)"
                >
                  {{ String(value).padStart(2, "0") }}
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>

      <p v-if="error" class="timer-error">{{ error }}</p>
      <footer>
        <button class="cancel-timer" @click="emit('clear')">取消提醒</button
        ><button class="cancel-dialog" @click="saveReminder">确认</button>
      </footer>
    </section>
  </div>
</template>

<style lang="scss">
@use "../styles/tokens" as tokens;

/* Reminder dialog */
.modal-backdrop {
  position: fixed;
  inset: 0;
  z-index: 5;
  display: grid;
  place-items: center;
  padding: 20px;
  background: rgba(24, 31, 42, 0.25);
}

.timer-dialog {
  width: min(330px, 100%);
  border: 1px solid tokens.$light-border;
  border-radius: 13px;
  background: #fff;
  color: #20252d;

  header,
  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 16px;
    border-color: tokens.$light-divider;
  }

  header {
    padding-top: 15px;
    padding-bottom: 10px;
  }
  h2 {
    margin: 0;
    font-size: 15px;
  }
  footer {
    margin-top: 11px;
    border-top: 1px solid tokens.$light-divider;
    button {
      border: 0;
      border-radius: 7px;
      padding: 6px 9px;
      background: transparent;
      font-size: 12px;
    }
  }

  .dialog-close {
    width: 27px;
    height: 27px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: #6d7989;
    font-size: 19px;
    line-height: 1;
  }
  .timer-option {
    display: grid;
    grid-template-columns: 76px 1fr;
    align-items: center;
    gap: 8px;
    padding: 9px 16px;
    > label {
      color: #586779;
      font-size: 13px;
    }
    > div {
      display: flex;
      align-items: center;
      gap: 6px;
    }
    input,
    .choose-time {
      min-width: 0;
      height: 32px;
      border: 1px solid tokens.$light-border;
      border-radius: 7px;
      padding: 0 7px;
      outline: 0;
      background: #fff;
      color: inherit;
    }
    input[type="number"] {
      width: 70px;
    }
    span {
      color: #718094;
      font-size: 12px;
      white-space: nowrap;
    }
  }
  .timer-error {
    margin: 7px 16px;
    color: #d85137;
    font-size: 12px;
  }
  .cancel-timer {
    color: #d85137;
  }
  .cancel-dialog {
    color: #687586;
  }
}

/* Time picker */
.time-option {
  position: relative;
  align-items: start;
  .time-field {
    position: relative;
    display: flex;
    width: 100%;
  }
  .choose-time {
    flex: 1;
    text-align: left;
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.5px;
  }
}
.time-popover {
  position: absolute;
  z-index: 10;
  top: 41px;
  left: 0;
  width: 124px;
  overflow: hidden;
  border: 1px solid tokens.$light-border;
  border-radius: 9px;
  background: #fff;
  .popover-wheels {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    height: 145px;
    overflow: hidden;
    background: #fff;
    &::before {
      position: absolute;
      z-index: 1;
      top: 51px;
      right: 8px;
      left: 8px;
      height: 42px;
      border-top: 1px solid tokens.$light-border;
      border-bottom: 1px solid tokens.$light-border;
      content: "";
      pointer-events: none;
    }
    &::after {
      position: absolute;
      inset: 0;
      z-index: 2;
      background: linear-gradient(#fff, transparent 28%, transparent 72%, #fff);
      content: "";
      pointer-events: none;
    }
    > span {
      position: relative;
      z-index: 3;
      margin: 0 -3px;
      color: #77879b;
      font-size: 17px;
    }
  }
  .popover-values {
    position: relative;
    z-index: 2;
    width: 40px;
    height: 145px;
    overflow-y: auto;
    padding: 51px 0;
    scroll-snap-type: y mandatory;
    scrollbar-width: none;
    touch-action: none;
    &.is-dragging {
      scroll-snap-type: none;
      cursor: grabbing;
    }
    &::-webkit-scrollbar {
      display: none;
    }
    button {
      display: block;
      width: 100%;
      height: 42px;
      padding: 0;
      scroll-snap-align: center;
      border: 0;
      background: transparent;
      color: #98a4b2;
      font-size: 16px;
      font-variant-numeric: tabular-nums;
      &.selected {
        color: #2867d1;
        font-size: 18px;
      }
    }
  }
}

/* Dark theme */
.dark {
  .modal-backdrop {
    background: rgba(0, 0, 0, 0.45);
  }
  .timer-dialog,
  .time-popover {
    border-color: tokens.$dark-border;
    background: #171717;
    color: #edf1f5;
  }
  .timer-dialog {
    header,
    footer {
      border-color: tokens.$dark-border;
    }
    .dialog-close,
    .cancel-dialog {
      color: #b6c1ce;
    }
    .timer-option {
      > label,
      span {
        color: #a7b3c0;
      }
      input,
      .choose-time {
        border-color: tokens.$dark-border;
        background: #111;
        color: #edf1f5;
      }
    }
  }
  .time-popover {
    .popover-wheels {
      background: #111;
      &::before {
        border-color: #3b3b3b;
      }
      &::after {
        background: linear-gradient(
          #111,
          transparent 28%,
          transparent 72%,
          #111
        );
      }
      > span {
        color: #ccc;
      }
    }
    .popover-values button {
      color: #767676;
      &.selected {
        color: #f3f3f3;
      }
    }
  }
}
</style>
