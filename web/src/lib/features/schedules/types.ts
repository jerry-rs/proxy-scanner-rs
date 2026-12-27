export type ScheduleType = 'fixed_delay' | 'cron';
export type TaskStatus = 'idle' | 'running' | 'succeeded' | 'failed';

export interface ScheduleRunner {
	id: number;
	runner_key: string;
	name: string;
	description: string;
	enabled: boolean;
	available: boolean;
	task_count: number;
	created_at: string;
	updated_at: string;
}

export interface UpdateScheduleRunnerInput {
	name?: string;
	description?: string;
	enabled?: boolean;
}

export interface ScheduleTask {
	id: number;
	runner_id: number;
	runner_key: string;
	runner_name: string;
	runner_enabled: boolean;
	runner_available: boolean;
	name: string;
	description: string;
	enabled: boolean;
	schedule_type: ScheduleType;
	interval_secs: number;
	cron_expr: string | null;
	status: TaskStatus;
	is_running: boolean;
	last_started_at: string | null;
	last_finished_at: string | null;
	next_run_at: string | null;
	run_count: number;
	last_error: string | null;
	created_at: string;
	updated_at: string;
}

export interface CreateScheduleTaskInput {
	runner_id?: number;
	runner_key?: string;
	name: string;
	description?: string;
	enabled?: boolean;
	schedule_type?: ScheduleType;
	interval_secs?: number;
	cron_expr?: string | null;
}

export interface UpdateScheduleTaskInput {
	runner_id?: number;
	runner_key?: string;
	name?: string;
	description?: string;
	enabled?: boolean;
	schedule_type?: ScheduleType;
	interval_secs?: number;
	cron_expr?: string | null;
}

export interface TriggerScheduleTaskResponse {
	task_id: number;
	task_name: string;
	runner_id: number;
	runner_key: string;
	status: string;
	message: string;
}
