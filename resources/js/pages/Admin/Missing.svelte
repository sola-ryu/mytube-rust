<script lang="ts">
    import { router } from '@inertiajs/svelte';
    import EmptyState from '../../components/EmptyState.svelte';
    import Pagination from '../../components/Pagination.svelte';
    import VideoCard from '../../components/VideoCard.svelte';
    import Layout from '../../layouts/Layout.svelte';
    import type { Paginator, Video } from '../../types/index';

    let {
        videos,
        params,
    }: {
        videos: Paginator<Video>;
        sort: string;
        source: string | null;
        params: Record<string, string | null>;
    } = $props();

    function updateFilter(name: 'sort' | 'source', value: string) {
        const query: Record<string, string> = {};
        for (const [key, val] of Object.entries(params)) {
            if (val !== null && val !== '') query[key] = val;
        }
        if (value !== '') query[name] = value;
        else delete query[name];
        router.get('/admin/missing', query, { preserveState: true, preserveScroll: true, replace: true });
    }

    function selectValue(name: 'sort' | 'source'): string {
        return params[name] ?? '';
    }

    function downloadVideo(uuid: string) {
        router.post(`/admin/missing/${uuid}/download`);
    }

    function downloadAll() {
        router.post('/admin/missing/download-all');
    }
</script>

<Layout>
    <div class="mb-6 flex flex-wrap items-baseline justify-between gap-2">
        <h1 class="text-xl font-semibold">Videos missing files</h1>
        <p class="text-sm text-zinc-500 dark:text-zinc-400">
            {videos.total}
            {videos.total === 1 ? 'video' : 'videos'}
        </p>
    </div>

    <div class="mb-6 flex flex-wrap items-end gap-3 rounded-xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
        <label class="flex flex-col gap-1 text-xs font-medium text-zinc-500 dark:text-zinc-400">
            Source
            <select
                value={selectValue('source')}
                onchange={(e) => updateFilter('source', e.currentTarget.value)}
                class="rounded-lg border border-zinc-300 bg-white px-2 py-1.5 text-sm text-zinc-900 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100"
            >
                <option value="">Any source</option>
                <option value="youtube">YouTube</option>
                <option value="twitch">Twitch</option>
                <option value="twitter">Twitter</option>
                <option value="floatplane">Floatplane</option>
            </select>
        </label>
        <label class="flex flex-col gap-1 text-xs font-medium text-zinc-500 dark:text-zinc-400">
            Sort
            <select
                value={selectValue('sort') || 'published_at'}
                onchange={(e) => updateFilter('sort', e.currentTarget.value)}
                class="rounded-lg border border-zinc-300 bg-white px-2 py-1.5 text-sm text-zinc-900 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100"
            >
                <option value="published_at">Published date</option>
                <option value="created_at">Added date</option>
            </select>
        </label>
        {#if videos.total > 0}
            <button
                type="button"
                onclick={downloadAll}
                class="ml-auto rounded-lg bg-red-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-red-700"
            >
                Download all missing
            </button>
        {/if}
    </div>

    {#if videos.data.length > 0}
        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
            {#each videos.data as video (video.uuid)}
                <div class="flex flex-col gap-2">
                    <VideoCard {video} />
                    <button
                        type="button"
                        onclick={() => downloadVideo(video.uuid)}
                        class="rounded-lg border border-zinc-300 px-3 py-1.5 text-sm hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
                    >
                        Download
                    </button>
                </div>
            {/each}
        </div>
        <Pagination links={videos.links} />
    {:else}
        <EmptyState message="No videos are missing local files" />
    {/if}
</Layout>
