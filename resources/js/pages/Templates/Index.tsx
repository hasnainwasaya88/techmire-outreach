import { router, useForm } from '@inertiajs/react';

import AppLayout from '../../layouts/AppLayout';

interface Template {
    id: number;
    name: string;
    subject: string;
    body: string;
    warnings: string[];
}

const input = 'rounded-md border border-slate-300 px-3 py-2 text-sm focus:border-indigo-500 focus:outline-none';

export default function Index({
    templates,
    variables,
    canCreate,
}: {
    templates: Template[];
    variables: string[];
    canCreate: boolean;
}) {
    return (
        <AppLayout title="Templates">
            <p className="mb-4 text-sm text-slate-600">
                Reusable emails for campaign steps. Variables: {variables.map((name) => `{{${name}}}`).join(' ')}. Write{' '}
                <code>{'{{first_name|there}}'}</code> to fall back when a contact has no value.
            </p>
            <div className="space-y-4">
                {canCreate && <Editor />}
                {templates.map((template) => (
                    <Editor key={template.id} template={template} />
                ))}
            </div>
        </AppLayout>
    );
}

function Editor({ template }: { template?: Template }) {
    const form = useForm({
        name: template?.name ?? '',
        subject: template?.subject ?? '',
        body: template?.body ?? 'Hi {{first_name|there}},\n\n\n\nBest wishes,\n{{sender_name}}',
    });

    return (
        <form
            className="grid gap-3 rounded-lg bg-white p-4 ring-1 ring-slate-200"
            onSubmit={(event) => {
                event.preventDefault();
                if (template) {
                    form.put(`/templates/${template.id}`, { preserveScroll: true });
                } else {
                    form.post('/templates', { preserveScroll: true, onSuccess: () => form.reset() });
                }
            }}
        >
            <p className="text-sm font-semibold">{template ? template.name : 'New template'}</p>
            <input
                className={input}
                placeholder="Template name"
                value={form.data.name}
                onChange={(e) => form.setData('name', e.target.value)}
            />
            {form.errors.name && <span className="text-xs text-red-600">{form.errors.name}</span>}
            <input
                className={input}
                placeholder="Subject"
                value={form.data.subject}
                onChange={(e) => form.setData('subject', e.target.value)}
            />
            <textarea
                rows={8}
                className={`${input} font-mono`}
                value={form.data.body}
                onChange={(e) => form.setData('body', e.target.value)}
            />
            {form.errors.body && <span className="text-xs text-red-600">{form.errors.body}</span>}
            {template && template.warnings.length > 0 && (
                <ul className="list-disc rounded-md bg-amber-50 py-2 pr-2 pl-6 text-xs text-amber-800">
                    {template.warnings.map((warning) => (
                        <li key={warning}>{warning}</li>
                    ))}
                </ul>
            )}
            <div className="flex gap-2">
                <button
                    disabled={form.processing}
                    className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                >
                    {template ? 'Save' : 'Create template'}
                </button>
                {template && (
                    <button
                        type="button"
                        className="px-4 py-2 text-sm text-red-600"
                        onClick={() => confirm('Delete this template?') && router.delete(`/templates/${template.id}`)}
                    >
                        Delete
                    </button>
                )}
            </div>
        </form>
    );
}
