<template>
  <section v-if="group" class="flex flex-col gap-4 py-4 px-8">
    <base-fieldset
      :legend="t('media.preferences.tabs.quality')"
      :label="t('media.preferences.labels.quality')"
    >
      <div class="flex flex-col gap-4 lg:flex-row lg:flex-wrap">
        <article class="rounded-box bg-base-100 p-4 lg:min-w-0 lg:w-[calc(50%-0.5rem)] lg:shrink-0">
          <h3 class="font-semibold mb-1">{{ t('media.steps.configure.format.formatSelect.placeholder') }}</h3>
          <p class="label mb-3">{{ t('media.preferences.hints.format') }}</p>
          <media-download-options
            :formats="group.formats"
            :default-value="optionsStore.getGlobalOptions()"
            v-model="selectedOptions"
            class="preferences-select flex gap-3 flex-col sm:flex-row"
            approximate
          />
        </article>

        <article class="rounded-box bg-base-100 p-4 lg:min-w-0 lg:w-[calc(50%-0.5rem)] lg:shrink-0">
          <h3 class="font-semibold mb-1">{{ t('settings.appearance.expandedOptions.options.encodings') }}</h3>
          <p class="label mb-3">{{ t('media.preferences.hints.encodings') }}</p>
          <media-encoding-options
            v-model="selectedEncodings"
            :audio-options="audioCodecOptions"
            :video-options="videoCodecOptions"
            :track-type="selectedTrackType"
            class="preferences-select flex gap-3 flex-col sm:flex-row"
          />
        </article>

        <article class="rounded-box bg-base-100 p-4 lg:min-w-0 lg:w-[calc(50%-0.5rem)] lg:shrink-0">
          <h3 class="font-semibold mb-1">{{ t('settings.appearance.expandedOptions.options.tracks') }}</h3>
          <p class="label mb-3">{{ t('media.preferences.hints.tracks') }}</p>
          <media-track-options
            v-model="selectedTracks"
            :audio-options="audioTrackOptions"
            :video-options="videoTrackOptions"
            :track-type="selectedTrackType"
            class="preferences-select flex gap-3 flex-col sm:flex-row"
          />
        </article>
      </div>
    </base-fieldset>
  </section>
</template>

<script setup lang="ts">
import { useMediaGroupStore } from '../../stores/media/group.ts';
import { Group } from '../../tauri/types/group.ts';
import MediaDownloadOptions from '../media-card/MediaDownloadOptions.vue';
import MediaEncodingOptions from '../media-card/MediaEncodingOptions.vue';
import MediaTrackOptions from '../media-card/MediaTrackOptions.vue';
import { DownloadOptions, EncodingOptions, TrackOptions, TrackType } from '../../tauri/types/media.ts';
import { useMediaOptionsStore } from '../../stores/media/options.ts';
import { computed, watch } from 'vue';
import BaseFieldset from '../base/BaseFieldset.vue';
import { useI18n } from 'vue-i18n';
import { useMediaResolutionSelection } from '../../composables/useMediaResolutionSelection';

const groupStore = useMediaGroupStore();
const optionsStore = useMediaOptionsStore();
const { t } = useI18n();

const { groupId } = defineProps({
  groupId: {
    type: String,
    required: true,
  },
});

const group = computed<Group | undefined>(() => groupStore.findGroupById(groupId));
const currentGroupId = computed(() => group.value?.id ?? '');

const selectedOptions = computed({
  get: () => optionsStore.getOptions(currentGroupId.value),
  set: (value: DownloadOptions) => optionsStore.setOptions(currentGroupId.value, value),
});

const selectedEncodings = computed({
  get: () => optionsStore.getEncodings(currentGroupId.value),
  set: (value: EncodingOptions | undefined) => {
    if (value) optionsStore.setEncodings(currentGroupId.value, value);
    else optionsStore.removeEncodings(currentGroupId.value);
  },
});
const selectedTracks = computed({
  get: () => optionsStore.getTracks(currentGroupId.value),
  set: (value: TrackOptions | undefined) => {
    if (value) optionsStore.setTracks(currentGroupId.value, value);
    else optionsStore.removeTracks(currentGroupId.value);
  },
});
const selectedTrackType = computed(() => selectedOptions.value?.trackType ?? TrackType.both);
const unavailableTrackSuffix = computed(() => t('media.steps.configure.tracks.unavailableForSelectedResolution'));
const availableTrackPrefix = computed(() => t('media.steps.configure.tracks.availableInResolutions'));
const {
  audioCodecOptions,
  videoCodecOptions,
  audioTrackOptions,
  videoTrackOptions,
} = useMediaResolutionSelection({
  formats: () => group.value?.formats ?? [],
  audioCodecs: () => group.value?.audioCodecs ?? [],
  videoCodecs: () => group.value?.videoCodecs ?? [],
  audioTracks: () => group.value?.audioTracks ?? [],
  videoTracks: () => group.value?.videoTracks ?? [],
  selectedOptions,
  approximate: true,
  unavailableTrackSuffix,
  availableTrackPrefix,
});

watch(selectedOptions, () => {
  if (!group.value) return;
  const globalOptions = optionsStore.getGlobalOptions();
  if (!selectedOptions.value && globalOptions) {
    optionsStore.applyOptionsToGroup(group.value, globalOptions);
  }
});
</script>

<style scoped>
.preferences-select :deep(.select) {
  width: 100%;
}
</style>
