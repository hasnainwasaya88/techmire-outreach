import { usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import type { SharedProps } from '../types';

export default function GuestLayout({ title, children }: { title: string; children: ReactNode }) {
    const { status } = usePage<SharedProps>().props;

    return (
        <div className="flex min-h-screen items-center justify-center bg-slate-50 px-4">
            <div className="w-full max-w-md rounded-xl bg-white p-8 shadow-sm ring-1 ring-slate-200">
                <p className="text-sm font-semibold tracking-wide text-indigo-600">Techmire Outreach</p>
                <h1 className="mt-1 mb-6 text-2xl font-semibold text-slate-900">{title}</h1>
                {status && <div className="mb-4 rounded-md bg-green-50 px-3 py-2 text-sm text-green-700">{status}</div>}
                {children}
            </div>
        </div>
    );
}
