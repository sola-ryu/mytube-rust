<script lang="ts">
    import { useForm } from '@inertiajs/svelte';
    import Layout from '../../layouts/Layout.svelte';

    const form = useForm({
        email: '',
        password: '',
        remember: true,
    });

    function submit(event: SubmitEvent) {
        event.preventDefault();
        form.post('/login');
    }
</script>

<Layout>
    <div class="mx-auto mt-10 max-w-sm">
        <div class="rounded-xl border border-zinc-200 bg-white p-6 shadow-sm dark:border-zinc-800 dark:bg-zinc-900">
            <h1 class="mb-6 text-xl font-semibold">Log in</h1>
            <form onsubmit={submit} class="flex flex-col gap-4">
                <label class="flex flex-col gap-1 text-sm font-medium">
                    Email
                    <input
                        type="email"
                        bind:value={form.email}
                        required
                        autocomplete="email"
                        class="rounded-lg border border-zinc-300 bg-white px-3 py-2 text-sm font-normal outline-none focus:border-red-500 focus:ring-1 focus:ring-red-500 dark:border-zinc-700 dark:bg-zinc-900"
                    />
                    {#if form.errors.email}
                        <span class="text-xs font-normal text-red-600 dark:text-red-400">{form.errors.email}</span>
                    {/if}
                </label>
                <label class="flex flex-col gap-1 text-sm font-medium">
                    Password
                    <input
                        type="password"
                        bind:value={form.password}
                        required
                        autocomplete="current-password"
                        class="rounded-lg border border-zinc-300 bg-white px-3 py-2 text-sm font-normal outline-none focus:border-red-500 focus:ring-1 focus:ring-red-500 dark:border-zinc-700 dark:bg-zinc-900"
                    />
                    {#if form.errors.password}
                        <span class="text-xs font-normal text-red-600 dark:text-red-400">
                            {form.errors.password}
                        </span>
                    {/if}
                </label>
                <label class="flex items-center gap-2 text-sm">
                    <input type="checkbox" bind:checked={form.remember} />
                    Remember me
                </label>
                <button
                    type="submit"
                    disabled={form.processing}
                    class="rounded-lg bg-red-600 px-3 py-2 text-sm font-medium text-white hover:bg-red-700 disabled:opacity-50"
                >
                    Log in
                </button>
            </form>
        </div>
    </div>
</Layout>
