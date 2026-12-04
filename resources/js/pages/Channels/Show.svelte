<script lang="ts">
    import ChannelTabs from '../../components/ChannelTabs.svelte';
    import DeleteButton from '../../components/DeleteButton.svelte';
    import FavoriteButton from '../../components/FavoriteButton.svelte';
    import Layout from '../../layouts/Layout.svelte';
    import { sourceLabel } from '../../lib/format';
    import type { Channel } from '../../types/index';

    let {
        channel,
        videos_count,
        playlists_count,
        is_favorite,
        description_html,
    }: {
        channel: Channel;
        videos_count: number;
        playlists_count: number;
        is_favorite: boolean;
        description_html: string;
    } = $props();
</script>

<Layout>
    <ChannelTabs {channel} active="about" videosCount={videos_count} playlistsCount={playlists_count} />

    <div class="flex flex-wrap items-center gap-3">
        <span class="text-sm text-zinc-500 dark:text-zinc-400">{sourceLabel(channel.source_type)}</span>
        <FavoriteButton kind="channel" uuid={channel.uuid} isFavorite={is_favorite} />
    </div>

    <div class="mt-4">
        <DeleteButton
            action={`/channels/${channel.uuid}`}
            options={[
                {
                    key: 'playlist_videos',
                    label: 'Also delete this channel’s playlists and their videos',
                },
                { key: 'files', label: 'Also delete the local files from disk' },
            ]}
            confirmTitle="Delete this channel from the archive?"
        />
    </div>

    {#if description_html}
        <div
            class="mt-4 max-w-3xl rounded-xl border border-zinc-200 bg-white p-4 text-sm whitespace-pre-wrap dark:border-zinc-800 dark:bg-zinc-900"
        >
            {@html description_html}
        </div>
    {:else}
        <p class="mt-4 text-sm text-zinc-500 dark:text-zinc-400">No description.</p>
    {/if}
</Layout>
