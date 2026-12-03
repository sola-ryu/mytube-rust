import type { PageProps } from '@inertiajs/core';

export type SourceType = 'youtube' | 'twitch' | 'twitter' | 'floatplane';

export type Visibility = 'public' | 'unlisted' | 'private';

export interface Channel {
    uuid: string;
    source_type: SourceType;
    external_id: string;
    title: string;
    description: string;
    custom_url: string | null;
    country: string | null;
    thumbnail_url: string | null;
    published_at: string | null;
    created_at: string;
    updated_at: string;
    videos_count?: number;
}

export interface Video {
    uuid: string;
    channel_id: string | null;
    source_type: SourceType;
    external_id: string;
    title: string;
    description: string;
    visibility: Visibility;
    is_livestream: boolean;
    duration: number | null;
    thumbnail_url: string | null;
    poster_url: string | null;
    published_at: string | null;
    created_at: string;
    updated_at: string;
    channel?: Channel | null;
    files_count?: number;
    files_max_height?: number | null;
}

export interface PlaylistItem {
    id: number;
    playlist_id: string | null;
    video_id: string | null;
    position: number;
    video?: Video | null;
}

export interface Playlist {
    uuid: string;
    channel_id: string | null;
    source_type: SourceType;
    external_id: string;
    title: string;
    description: string;
    created_at: string;
    updated_at: string;
    channel?: Channel | null;
    first_item?: PlaylistItem | null;
    items?: PlaylistItem[];
    items_count?: number;
    duration?: number;
}

export interface FileView {
    id: number;
    url: string | null;
    size: number | null;
    height: number | null;
    mime_type: string;
}

export interface PaginatorLink {
    url: string | null;
    label: string;
    active: boolean;
}

export interface Paginator<T> {
    data: T[];
    current_page: number;
    last_page: number;
    per_page: number;
    total: number;
    links: PaginatorLink[];
}

export interface AuthUser {
    id: number;
    name: string;
    email: string;
    role: string;
}

export interface SharedProps extends PageProps {
    name: string;
    auth: { user: AuthUser | null };
    status?: string | null;
}
