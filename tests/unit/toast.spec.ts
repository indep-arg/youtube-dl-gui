import { beforeEach, describe, expect, it } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { useToastStore } from '../../src/stores/toast';

describe('toast store', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it('keeps the other toasts when the id is not found', () => {
    const store = useToastStore();
    store.showToast('first', { duration: 0 });
    store.showToast('second', { duration: 0 });

    store.removeToast(-1);

    expect(store.toasts.map(toast => toast.message)).toEqual(['first', 'second']);
  });
});
