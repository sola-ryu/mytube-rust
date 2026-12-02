import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/svelte';
import { mount, type Component } from 'svelte';

void createInertiaApp({
    resolve: (name) => {
        const pages = import.meta.glob<{ default: Component }>(
            './pages/**/*.svelte',
            { eager: true },
        );
        const page = pages[`./pages/${name}.svelte`];
        if (!page) throw new Error(`Unknown page: ${name}`);
        return page;
    },
    setup({ el, App, props }) {
        if (el === null) throw new Error('Inertia root element not found');
        mount(App, { target: el, props });
    },
    progress: {
        color: '#F53003',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
