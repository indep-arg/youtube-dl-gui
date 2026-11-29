import { computed } from 'vue';
import { useRouter } from 'vue-router';
import { useMediaStore } from '../stores/media/media.ts';
import { useMediaOptionsStore } from '../stores/media/options.ts';
import { MediaState, useMediaStateStore } from '../stores/media/state.ts';

/** The download button of the group pages: it starts or resumes the group and goes back to the queue. */
export function useGroupDownload(groupId: () => string) {
  const router = useRouter();
  const mediaStore = useMediaStore();
  const stateStore = useMediaStateStore();
  const optionsStore = useMediaOptionsStore();

  const isPaused = computed(() => {
    const state = stateStore.getGroupState(groupId());
    return state === MediaState.paused || state === MediaState.pausedList;
  });

  function downloadItem(): void {
    const id = groupId();
    const options = optionsStore.getOptions(id);
    if (!options) {
      console.warn(`No options found for group: ${id}, cannot download.`);
      return;
    }
    void mediaStore.downloadGroup(id, options);
    void router.push(`/`);
  }

  return { isPaused, downloadItem };
}
