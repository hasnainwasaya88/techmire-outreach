import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#F53003',
    },
});

// An expired session (401) or a stale CSRF token after it (419) would otherwise leave the page
// half-updated behind an error box. Reloading the page sends the browser to the login page, and
// back here after signing in.
router.on('httpException', (event) => {
    const { status } = event.detail.response;
    if (status === 401 || status === 419) {
        event.preventDefault();
        window.location.reload();
    }
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
