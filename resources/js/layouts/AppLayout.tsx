import { Head, Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import type { SharedProps } from '../types';

const navigation = [
    { label: 'Dashboard', href: '/dashboard' },
    { label: 'Summary', href: '/summary' },
    { label: 'Mailboxes', href: '/mailboxes' },
    { label: 'Domains', href: '/domains' },
    { label: 'Contacts', href: '/contacts' },
    { label: 'Lists', href: '/lists' },
    { label: 'Imports', href: '/imports' },
    { label: 'Campaigns', href: '/campaigns' },
    { label: 'Templates', href: '/templates' },
    { label: 'Inbox', href: '/inbox' },
    { label: 'Suppression', href: '/suppression' },
    { label: 'Settings', href: '/settings' },
];

export default function AppLayout({ title, children }: { title: string; children: ReactNode }) {
    const page = usePage<SharedProps>();
    const { auth, status, error } = page.props;
    const canViewAudit = auth.abilities?.includes('audit.view');
    const items = canViewAudit ? [...navigation, { label: 'Audit log', href: '/audit-logs' }] : navigation;

    return (
        <div className="flex min-h-screen bg-slate-50 text-slate-900">
            <Head title={title} />
            <aside className="flex w-60 shrink-0 flex-col border-r border-slate-200 bg-white">
                <div className="border-b border-slate-200 px-5 py-4">
                    <p className="text-sm font-semibold text-indigo-600">Techmire Outreach</p>
                    <p className="truncate text-xs text-slate-500">{auth.organization?.name}</p>
                </div>
                <nav className="flex flex-1 flex-col gap-1 p-3">
                    {items.map((item) => (
                        <Link
                            key={item.href}
                            href={item.href}
                            className={`rounded-md px-3 py-2 text-sm ${
                                page.url.startsWith(item.href)
                                    ? 'bg-indigo-50 font-medium text-indigo-700'
                                    : 'text-slate-600 hover:bg-slate-100'
                            }`}
                        >
                            <span className="flex items-center justify-between">
                                {item.label}
                                {item.href === '/inbox' && (auth.inbox_unread ?? 0) > 0 && (
                                    <span className="rounded-full bg-indigo-600 px-1.5 text-xs font-medium text-white">
                                        {auth.inbox_unread}
                                    </span>
                                )}
                                {item.href === '/summary' && (auth.summary_unseen ?? 0) > 0 && (
                                    <span className="rounded-full bg-green-600 px-1.5 text-xs font-medium text-white">
                                        {auth.summary_unseen}
                                    </span>
                                )}
                            </span>
                        </Link>
                    ))}
                </nav>
                <div className="border-t border-slate-200 p-4 text-sm">
                    <p className="font-medium">{auth.user?.name}</p>
                    <p className="text-xs text-slate-500">{auth.role?.replace('_', ' ')}</p>
                    <Link
                        href="/logout"
                        method="post"
                        as="button"
                        className="mt-2 text-xs text-slate-500 hover:text-slate-900"
                    >
                        Log out
                    </Link>
                </div>
            </aside>
            <main className="flex-1 p-8">
                <h1 className="mb-6 text-2xl font-semibold">{title}</h1>
                {status && <div className="mb-4 rounded-md bg-green-50 px-3 py-2 text-sm text-green-700">{status}</div>}
                {error && <div className="mb-4 rounded-md bg-red-50 px-3 py-2 text-sm text-red-700">{error}</div>}
                {children}
            </main>
        </div>
    );
}
