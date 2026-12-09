import { Link } from '@inertiajs/react';

import type { Paginated } from '../types';

export default function Pagination({ page }: { page: Paginated<unknown> }) {
    if (page.last_page <= 1) {
        return null;
    }

    return (
        <nav className="mt-4 flex flex-wrap items-center gap-1 text-sm">
            {page.links.map((link, index) =>
                link.url ? (
                    <Link
                        key={index}
                        href={link.url}
                        preserveScroll
                        className={`rounded-md px-3 py-1 ring-1 ring-slate-200 ${
                            link.active ? 'bg-indigo-600 text-white' : 'bg-white text-slate-700 hover:bg-slate-50'
                        }`}
                        dangerouslySetInnerHTML={{ __html: link.label }}
                    />
                ) : (
                    <span
                        key={index}
                        className="px-2 text-slate-400"
                        dangerouslySetInnerHTML={{ __html: link.label }}
                    />
                ),
            )}
            <span className="ml-2 text-slate-500">
                {page.from}–{page.to} of {page.total}
            </span>
        </nav>
    );
}
