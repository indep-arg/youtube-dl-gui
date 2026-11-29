import { describe, expect, it, vi } from 'vitest';
import { defineComponent, h, nextTick, ref } from 'vue';
import { mount } from '@vue/test-utils';

const { readText } = vi.hoisted(() => ({ readText: vi.fn(() => Promise.resolve('')) }));
vi.mock('@tauri-apps/plugin-clipboard-manager', () => ({ readText }));

import { useClipboard } from '../../src/composables/useClipboard';

describe('useClipboard', () => {
  it('does not read the clipboard while polling is off', async () => {
    readText.mockClear();
    const doPolling = ref(false);
    mount(defineComponent({
      setup() {
        useClipboard({ doPolling });
        return () => h('div');
      },
    }));
    await nextTick();

    expect(readText).not.toHaveBeenCalled();
  });
});
