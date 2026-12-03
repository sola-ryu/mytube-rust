<script lang="ts">
    import ChannelTabs from '../../components/ChannelTabs.svelte';
    import EmptyState from '../../components/EmptyState.svelte';
    import PlaylistCard from '../../components/PlaylistCard.svelte';
    import Layout from '../../layouts/Layout.svelte';
    import type { Channel, Playlist } from '../../types/index';

    let {
        channel,
        playlists,
        videos_count,
        playlists_count,
        is_favorite,
    }: {
        channel: Channel;
        playlists: Playlist[];
        videos_count: number;
        playlists_count: number;
        is_favorite: boolean;
    } = $props();
</script>

<Layout>
    <ChannelTabs {channel} active="playlists" videosCount={videos_count} playlistsCount={playlists_count} />

    {#if playlists.length > 0}
        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
            {#each playlists as playlist (playlist.uuid)}
                <PlaylistCard {playlist} />
            {/each}
        </div>
    {:else}
        <EmptyState message="No playlists from this channel yet." />
    {/if}
</Layout>
