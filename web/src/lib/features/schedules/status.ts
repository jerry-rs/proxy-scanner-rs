import type { ScheduleTask } from './types.js';

export interface TaskStatusBadge {
	text: string;
	className: string;
}

export function getTaskStatusBadge(task: ScheduleTask): TaskStatusBadge {
	if (task.is_running || task.status === 'running') {
		return {
			text: '运行中',
			className: 'bg-amber-500/15 text-amber-700 dark:text-amber-300'
		};
	}
	if (task.status === 'failed') {
		return {
			text: '最近失败',
			className: 'bg-destructive/15 text-destructive'
		};
	}
	if (task.status === 'succeeded') {
		return {
			text: '正常',
			className: 'bg-emerald-500/15 text-emerald-600 dark:text-emerald-400'
		};
	}
	return {
		text: '空闲',
		className: 'bg-muted text-muted-foreground'
	};
}
