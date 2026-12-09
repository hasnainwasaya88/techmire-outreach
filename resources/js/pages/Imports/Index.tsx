import { Link } from '@inertiajs/react';

import StatusBadge from '../../components/StatusBadge';
import AppLayout from '../../layouts/AppLayout';
import { formatDate } from '../../labels';
import type { Import } from '../../types';

export default function Index({ imports, canCreate }: { imports: Import[]; canCreate: boolean }) {
    return (
        <AppLayout title="Imports">
            {canCreate && (
                <Link
                    href="/imports/create"
                    className="mb-4 inline-block rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white"
                >
                    New import
                </Link>
            )}
            <table className="w-full overflow-hidden rounded-lg bg-white text-left text-sm ring-1 ring-slate-200">
                <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                    <tr>
                        <th className="px-4 py-2">File</th>
                        <th className="px-4 py-2">Source</th>
                        <th className="px-4 py-2">Status</th>
                        <th className="px-4 py-2">Rows</th>
                        <th className="px-4 py-2">Added / updated / skipped / suppressed / errors</th>
                        <th className="px-4 py-2">Uploaded</th>
                    </tr>
                </thead>
                <tbody>
                    {imports.map((item) => (
                        <tr key={item.id} className="border-t border-slate-100">
                            <td className="px-4 py-2">
                                <Link href={`/imports/${item.id}`} className="text-indigo-600">
                                    {item.file_name}
                                </Link>
                            </td>
                            <td className="px-4 py-2">{item.source}</td>
                            <td className="px-4 py-2">
                                <StatusBadge
                                    status={item.status === 'uploaded' ? 'pending' : item.status}
                                    label={item.status}
                                />
                            </td>
                            <td className="px-4 py-2">{item.total_rows}</td>
                            <td className="px-4 py-2">
                                {item.status === 'completed'
                                    ? `${item.created_count} / ${item.updated_count} / ${item.skipped_count} / ${item.suppressed_count} / ${item.invalid_rows}`
                                    : '—'}
                            </td>
                            <td className="px-4 py-2 text-slate-500">{formatDate(item.created_at)}</td>
                        </tr>
                    ))}
                    {imports.length === 0 && (
                        <tr>
                            <td colSpan={6} className="px-4 py-6 text-center text-slate-500">
                                No imports yet.
                            </td>
                        </tr>
                    )}
                </tbody>
            </table>
        </AppLayout>
    );
}
