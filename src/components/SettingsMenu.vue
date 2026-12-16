<script setup lang="ts">
defineProps<{
  theme: "light" | "dark";
  fontSize: number;
  autostartEnabled: boolean;
  canConfigureAutostart: boolean;
}>();
const emit = defineEmits<{
  toggleTheme: [];
  decreaseFont: [];
  increaseFont: [];
  toggleAutostart: [];
}>();
</script>

<template>
  <div class="settings-menu" @mousedown.stop>
    <div class="setting-row">
      <span>主题</span
      ><button @click="emit('toggleTheme')">
        {{ theme === "dark" ? "深色" : "浅色" }}
      </button>
    </div>
    <div class="setting-row">
      <span>字体大小</span>
      <div>
        <button :disabled="fontSize <= 13" @click="emit('decreaseFont')">
          −</button
        ><span>{{ fontSize }}</span
        ><button :disabled="fontSize >= 24" @click="emit('increaseFont')">
          +
        </button>
      </div>
    </div>
    <div v-if="canConfigureAutostart" class="setting-row">
      <span>开机自启动</span
      ><button
        :class="['switch', { on: autostartEnabled }]"
        :aria-pressed="autostartEnabled"
        @click="emit('toggleAutostart')"
      >
        <span></span>
      </button>
    </div>
  </div>
</template>

<style lang="scss">
.settings-menu {
  position: absolute;
  z-index: 15;
  top: 43px;
  right: 38px;
  width: 188px;
  border: 1px solid #111;
  border-radius: 9px;
  padding: 5px;
  background: #fff;
}
.setting-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 36px;
  padding: 0 7px;
  font-size: 12px;
  > button,
  > div > button {
    border: 0;
    border-radius: 6px;
    background: #f3f3f3;
    color: inherit;
  }
  > button {
    padding: 5px 8px;
  }
  > div {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  > div > button {
    width: 24px;
    height: 24px;
  }
  .switch {
    width: 32px;
    height: 18px;
    padding: 2px;
    border-radius: 99px;
    background: #454545;
    span {
      display: block;
      width: 14px;
      height: 14px;
      border-radius: 50%;
      background: #ccc;
      transition: transform 0.16s ease;
    }
    &.on {
      background: #111;
      span {
        background: #fff;
        transform: translateX(14px);
      }
    }
  }
}
.dark .settings-menu {
  border-color: #303030;
  background: #171717;
  .setting-row > button,
  .setting-row > div > button {
    background: #000;
    color: #edf1f5;
    &:hover {
      background: #fff;
      color: #111;
    }
  }
}
</style>
