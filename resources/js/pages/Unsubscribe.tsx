import { router } from '@inertiajs/react';
import { useState } from 'react';

import GuestLayout from '../layouts/GuestLayout';

export default function Unsubscribe({ email, done }: { email: string; done: boolean }) {
    const [processing, setProcessing] = useState(false);

    if (done) {
        return (
            <GuestLayout title="You're unsubscribed">
                <p className="text-sm text-slate-600">
                    <strong>{email}</strong> won't receive any more emails from Techmire Solutions.
                </p>
            </GuestLayout>
        );
    }

    return (
        <GuestLayout title="Unsubscribe">
            <p className="mb-6 text-sm text-slate-600">
                Stop all emails from Techmire Solutions to <strong>{email}</strong>?
            </p>
            <button
                type="button"
                disabled={processing}
                onClick={() =>
                    router.post(
                        window.location.pathname + window.location.search,
                        {},
                        {
                            onStart: () => setProcessing(true),
                            onFinish: () => setProcessing(false),
                        },
                    )
                }
                className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
            >
                Unsubscribe
            </button>
        </GuestLayout>
    );
}
