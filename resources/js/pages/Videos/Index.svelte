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

    type FilterName = 'sort' | 'source' | 'visibility' | 'files' | 'resolution' | 'mime_type';

    function updateFilter(name: FilterName, value: string) {
        const query: Record<string, string> = {};
        for (const [key, val] of Object.entries(params)) {
            if (val !== null && val !== '') query[key] = val;
        }
        if (value !== '') query[name] = value;
        else delete query[name];
        router.get('/videos', query, { preserveState: true, preserveScroll: true, replace: true });
    }

    function selectValue(name: FilterName): string {
        return params[name] ?? '';
    }
</script>

<Layout>
    <div class="mb-6 flex flex-wrap items-baseline justify-between gap-2">
        <h1 class="text-xl font-semibold">Videos</h1>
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
            Visibility
            <select
                value={selectValue('visibility')}
                onchange={(e) => updateFilter('visibility', e.currentTarget.value)}
                class="rounded-lg border border-zinc-300 bg-white px-2 py-1.5 text-sm text-zinc-900 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100"
            >
                <option value="">Any visibility</option>
                <option value="public">Public</option>
                <option value="unlisted">Unlisted</option>
                <option value="private">Private</option>
            </select>
        </label>
        <label class="flex flex-col gap-1 text-xs font-medium text-zinc-500 dark:text-zinc-400">
            Local files
            <select
                value={selectValue('files')}
                onchange={(e) => updateFilter('files', e.currentTarget.value)}
                class="rounded-lg border border-zinc-300 bg-white px-2 py-1.5 text-sm text-zinc-900 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100"
            >
                <option value="">With or without</option>
                <option value="true">With files</option>
                <option value="false">Without files</option>
            </select>
        </label>
        <label class="flex flex-col gap-1 text-xs font-medium text-zinc-500 dark:text-zinc-400">
            Resolution
            <select
                value={selectValue('resolution')}
                onchange={(e) => updateFilter('resolution', e.currentTarget.value)}
                class="rounded-lg border border-zinc-300 bg-white px-2 py-1.5 text-sm text-zinc-900 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100"
            >
                <option value="">Any resolution</option>
                <option value="portrait">Portrait</option>
                <option value="2160">2160p</option>
                <option value="1440">1440p</option>
                <option value="1080">1080p</option>
                <option value="720">720p</option>
                <option value="480">480p</option>
                <option value="360">360p</option>
            </select>
        </label>
        <label class="flex flex-col gap-1 text-xs font-medium text-zinc-500 dark:text-zinc-400">
            Format
            <select
                value={selectValue('mime_type')}
                onchange={(e) => updateFilter('mime_type', e.currentTarget.value)}
                class="rounded-lg border border-zinc-300 bg-white px-2 py-1.5 text-sm text-zinc-900 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100"
            >
                <option value="">Any format</option>
                <option value="video/mp4">MP4</option>
                <option value="video/webm">WebM</option>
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
    </div>

    {#if videos.data.length > 0}
        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
            {#each videos.data as video (video.uuid)}
                <VideoCard {video} />
            {/each}
        </div>
        <Pagination links={videos.links} />
    {:else}
        <EmptyState message="No available videos" />
    {/if}
</Layout>
