<script lang="ts">
    import { router } from '@inertiajs/svelte';
    import ChannelCard from '../../components/ChannelCard.svelte';
    import EmptyState from '../../components/EmptyState.svelte';
    import Pagination from '../../components/Pagination.svelte';
    import Layout from '../../layouts/Layout.svelte';
    import type { Channel, Paginator } from '../../types/index';

    let {
        channels,
        sort,
        source,
    }: {
        channels: Paginator<Channel>;
        sort: string;
        source: string | null;
    } = $props();

    function updateFilter(name: string, value: string) {
        const query: Record<string, string> = {};
        if (value !== '') query[name] = value;
        router.get('/channels', query, { preserveState: true, preserveScroll: true, replace: true });
    }
</script>

<Layout>
    <div class="mb-6 flex flex-wrap items-baseline justify-between gap-2">
        <h1 class="text-xl font-semibold">Channels</h1>
        <p class="text-sm text-zinc-500 dark:text-zinc-400">
            {channels.total}
            {channels.total === 1 ? 'channel' : 'channels'}
        </p>
    </div>

    <div class="mb-6 flex flex-wrap items-end gap-3 rounded-xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
        <label class="flex flex-col gap-1 text-xs font-medium text-zinc-500 dark:text-zinc-400">
            Source
            <select
                value={source ?? ''}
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
                value={sort}
                onchange={(e) => updateFilter('sort', e.currentTarget.value)}
                class="rounded-lg border border-zinc-300 bg-white px-2 py-1.5 text-sm text-zinc-900 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100"
            >
                <option value="published_at">Published date</option>
                <option value="created_at">Added date</option>
            </select>
        </label>
    </div>

    {#if channels.data.length > 0}
        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
            {#each channels.data as channel (channel.uuid)}
                <ChannelCard {channel} />
            {/each}
        </div>
        <Pagination links={channels.links} />
    {:else}
        <EmptyState message="No channels found." />
    {/if}
</Layout>
